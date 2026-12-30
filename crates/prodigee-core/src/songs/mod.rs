//! Whole songs that come with the program, to hear what it can do and to see
//! how it is done: they are written with the same operations as any other.

use crate::analysis::render;
use crate::ops::Op;
use crate::project::{OUT, Project};
use crate::take::{Take, Takes};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

mod cum;
mod cure;
mod glass;
mod lanterns;
mod lightning;
mod neon;
mod snow;
mod table;
mod teeth;
mod velvet;
mod wire;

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
    DemoSong { name: "Velvet engine", about: "Low guitars that weigh and float, and the synthesizers of a night drive: from a whisper under water to a wall of everything, with somebody who sings it in Spanish", make: velvet::song },
    DemoSong { name: "Slow lightning", about: "Late and slow, 82 bpm: a kit in a small room, an old bass, an electric piano through two microphones, strings, and somebody who sings it in English", make: lightning::song },
    DemoSong { name: "Ten feet of wire", about: "Rock, 94 bpm: two guitars with their valves and two microphones each, a bass with a pick, an organ that turns, and a kit without a door", make: wire::song },
    DemoSong { name: "Glasshouse", about: "Night music, 122 bpm: generators that think at their own pace, a bass that writes itself, and stairs of echoes that climb", make: glass::song },
    DemoSong { name: "Teeth of gold", about: "Fast and broken, 174 bpm: basses that talk and bite, a kit in pieces, somebody who shows their gold, and three distortions at once", make: teeth::song },
    DemoSong { name: "The weight of snow", about: "Without drums and in 7.1.4: 256 sines, a cello alone, a horizon without walls, and one wave that rises and goes", make: snow::song },
    DemoSong { name: "How I Could just Cure a Man", about: "Rap and riffs, 92 bpm: one guitar that changes its way of playing in each part, a bass with teeth, a dry kit, a switch and two pedals for a solo, and somebody who shouts what a cure is worth", make: cure::song },
    DemoSong { name: "Cum Dederit", about: "Baroque, slow and in 12/8: the aria of the Nisi Dominus by Vivaldi, with a contralto who sings it in Latin, recorded strings, a small organ and a church", make: cum::song },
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

    /// A knob that is still in each part of the song: from each of these moments, that value.
    fn turns(&mut self, id: &str, param: &str, parts: &[(f32, f32)]) {
        let before = parts.windows(2).map(|w| (w[1].0 - 0.1, w[0].1));
        let mut points: Vec<(f32, f32)> = parts.iter().copied().chain(before).collect();
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.moves(id, param, &points);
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

    /// What goes to each of the sends of the desk, and comes back by the same number.
    fn places(&mut self, all: &[(&str, &str, &str, Value)]) {
        for (n, (kind, id, preset, params)) in all.iter().enumerate() {
            self.add(kind, id, preset, params.clone());
            self.wire(&format!("out.send{0}>{id}.in {id}.out>out.return{0}", n + 1));
        }
    }

    /// The end of the desk: glue, and the module that finishes a mix. Its numbers are
    /// those that it gave itself by listening to the song.
    fn finish(&mut self, params: Value) {
        self.add("finisher", "last", "", params);
        self.wire("out.insert_send>last.in last.out>out.insert_return");
        self.set("out", json!({"comp_on": "on", "comp_threshold": -10, "comp_ratio": "2:1", "comp_attack": "30 ms", "comp_release": "0.3 s"}));
    }

    /// Channels that go together to another one.
    fn group(&mut self, id: &str, name: &str, params: Value, ids: &str) {
        self.add("channel", id, "", params);
        self.ops.push(json!({"op": "track", "id": id, "name": name}));
        for one in ids.split_whitespace() {
            self.ops.push(json!({"op": "route", "id": format!("{one}_ch"), "to": id}));
        }
    }

    fn parts(&mut self, bpm: f32, names: &[(f32, &str)]) {
        self.ops.push(json!({"op": "tempo", "bpm": bpm}));
        self.ops.push(json!({"op": "markers", "markers": names.iter().map(|(step, name)| json!({"step": step, "name": name})).collect::<Vec<_>>()}));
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

/// A row of a drum machine: `X` is strong, `x` less, `o` soft and `-` hardly.
fn row(pitch: u8, steps: &str) -> Vec<N> {
    let force = |c| match c { 'X' => 1.0, 'x' => 0.82, 'o' => 0.55, '-' => 0.28, _ => 0.0 };
    steps.chars().filter(|c| *c != ' ').enumerate().filter(|(_, c)| force(*c) > 0.0).map(|(i, c)| (i as f32, pitch, 1.0, force(c))).collect()
}

/// The sixteenths between the eighths come late, by a part of a step.
fn lazy(notes: &[N], by: f32) -> Vec<N> {
    notes.iter().map(|&(s, p, l, v)| (if s.fract() == 0.0 && s as i32 % 2 == 1 { s + by } else { s }, p, l, v)).collect()
}

/// The same notes, played: no two blows are as strong nor as exact as each other, and the
/// arm goes a little up and down with the bars. What is under the palm stays there.
fn by_hand(notes: &[N], seed: u32, loose: f32) -> Vec<N> {
    let dice = |x: f32, salt: u32| -> f32 {
        let n = ((x * 24.0).round() as u32).wrapping_mul(0x9e37_79b1) ^ seed.wrapping_mul(0x85eb_ca6b) ^ salt.wrapping_mul(0xc2b2_ae35);
        let n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
        let n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
        ((n ^ (n >> 15)) % 2001) as f32 / 1000.0 - 1.0
    };
    notes.iter().map(|&(x, p, l, v)| {
        let arm = 0.03 * (x / 23.0 + seed as f32).sin();
        let force = v * (1.0 + arm + 0.09 * dice(x, 1) + 0.04 * dice(x, 2 + p as u32));
        let force = if v < 0.3 { force } else if v < 0.6 { force.clamp(0.32, 0.585) } else { force.clamp(0.63, 1.0) };
        ((x + loose * 0.5 * (dice(x, 90) + dice(x, 91))).max(0.0), p, l * (0.965 + 0.035 * dice(x, 200 + p as u32)), force)
    }).collect()
}

fn softer(notes: &[N], by: f32) -> Vec<N> {
    notes.iter().map(|&(s, p, l, v)| (s, p, l, (v * by).clamp(0.05, 1.0))).collect()
}

/// The same thing `n` times, every `each` steps.
fn times(n: usize, each: f32, notes: &[N]) -> Vec<N> {
    (0..n).flat_map(|i| moved(notes, i as f32 * each, 0)).collect()
}

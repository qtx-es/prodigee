use super::{Base, LENGTHS, Later, Pulse, Queue, RATES, Turn, dice};
use crate::catalog::{PITCH, Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{BLOCK, Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    on: choice("On", "Drummer", SWITCH, 1),
    plays: choice("Plays", "Drummer", &["with the song", "while a key is held"], 0),
    x: lin("Style", "Map", 0.0, 1.0, 0.0, ""),
    y: lin("Busy", "Map", 0.0, 1.0, 0.3, ""),
    chaos: lin("Chaos", "Map", 0.0, 1.0, 0.1, ""),
    kick: lin("Kick", "Density", 0.0, 1.0, 0.5, ""),
    snare: lin("Snare", "Density", 0.0, 1.0, 0.45, ""),
    hat: lin("Hat", "Density", 0.0, 1.0, 0.5, ""),
    perc: lin("Perc", "Density", 0.0, 1.0, 0.0, ""),
    rate: choice("Rate", "Time", RATES, 4),
    length: whole("Steps", "Time", 1.0, 32.0, 32.0, ""),
    shuffle: lin("Shuffle", "Time", 0.0, 1.0, 0.0, ""),
    accent: lin("Accent", "Velocity", 0.0, 1.0, 0.6, ""),
    velocity: lin("Velocity", "Velocity", 0.05, 1.0, 0.9, ""),
    kick_note: whole("Kick", "Keys", 0.0, 127.0, 36.0, PITCH),
    snare_note: whole("Snare", "Keys", 0.0, 127.0, 38.0, PITCH),
    hat_note: whole("Hat", "Keys", 0.0, 127.0, 42.0, PITCH),
    perc_note: whole("Perc", "Keys", 0.0, 127.0, 37.0, PITCH),
    seed: whole("Seed", "Map", 1.0, 999.0, 1.0, ""),
}

const PRESETS: &[Preset] = &[
    Preset { name: "House", group: "Drums", params: "x=0 y=0.4 kick=0.45 snare=0.5 hat=0.55 perc=0.2" },
    Preset { name: "Techno", group: "Drums", params: "x=0 y=0.9 kick=0.5 snare=0.25 hat=0.75 perc=0.45 chaos=0.2" },
    Preset { name: "Boom bap", group: "Drums", params: "x=0.5 y=0.35 kick=0.55 snare=0.5 hat=0.5 perc=0 shuffle=0.35" },
    Preset { name: "Funk", group: "Drums", params: "x=0.5 y=1 kick=0.6 snare=0.7 hat=0.7 perc=0.1 accent=0.9" },
    Preset { name: "Breakbeat", group: "Drums", params: "x=1 y=0.6 kick=0.6 snare=0.65 hat=0.6 perc=0.2" },
    Preset { name: "Half time", group: "Drums", params: "x=1 y=0 kick=0.5 snare=0.4 hat=0.85 perc=0.3" },
];

pub static SPEC: Spec = Spec {
    kind: "drummer",
    title: "Drummer",
    about: "Before a drum machine: plays drums by itself while the song plays, over a map of styles. `x` goes from four on the floor through hip hop and funk to breaks, and `y` from simple to busy; between them the patterns melt. `kick`, `snare`, `hat` and `perc` are how many of the hits of each one sound: 0 is none and 0.5 the usual. `chaos` changes some hits in each bar. What the clips have sounds too, over it. To choose where it plays, use `plays` held and put in the track one long note for each part. Connect drummer.notes -> drums.notes.",
    color: [110, 74, 44],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[notes("notes")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Drummer { base: Base::default(), pulse: Pulse::default(), ends: Queue::new(64), step: 0, shown: 0 }),
};

/// How much each of the 16 steps asks to be played, from 0 to 9. In each place
/// of the map: kick, snare, hat and percussion.
type Style = [&'static [u8; 16]; 4];
/// By rows, from simple to busy; in each one, the styles.
const MAP: [[Style; 3]; 3] = [
    [
        [b"9000900090009000", b"0000900000009000", b"0090009000900090", b"0000000000030000"],
        [b"9000000050900000", b"0000900000009000", b"9050905090509050", b"0000000300000000"],
        [b"9000000000300000", b"0000000090000000", b"9292929292929292", b"0003000000400020"],
    ],
    [
        [b"9000900092009003", b"0000900100009020", b"3190319031903192", b"0040020030040020"],
        [b"9020003090600010", b"0000900203009001", b"9161916191619163", b"0002004000020300"],
        [b"9010003006900020", b"0000900203009020", b"9070907190709170", b"0030010400300104"],
    ],
    [
        [b"9002901291039124", b"0100900201029043", b"5392539253925394", b"4052305240523052"],
        [b"9025013092610430", b"0103901403129035", b"9474947494749476", b"0230410302304103"],
        [b"9031004206930142", b"0204901503149046", b"9583958495839585", b"3140315031403150"],
    ],
];

struct Drummer {
    base: Base,
    pulse: Pulse,
    ends: Queue,
    step: i64,
    shown: usize,
}

/// How much a step asks for each drum, from 0 to 1, in a place of the map.
fn wants(x: f64, y: f64, drum: usize, step: usize) -> f64 {
    let at = |v: f64| {
        let place = v.clamp(0.0, 1.0) * 2.0;
        let first = (place as usize).min(1);
        (first, place - first as f64)
    };
    let ((x, fx), (y, fy)) = (at(x), at(y));
    let get = |x: usize, y: usize| (MAP[y][x][drum][step % 16] - b'0') as f64 / 9.0;
    (get(x, y) * (1.0 - fx) + get(x + 1, y) * fx) * (1.0 - fy) + (get(x, y + 1) * (1.0 - fx) + get(x + 1, y + 1) * fx) * fy
}

/// The velocity of a hit in a step, or 0. `bar` counts the turns.
fn hit(p: &[f64], drum: usize, step: usize, bar: i64) -> f64 {
    let g = |i: P| p[i as usize];
    let density = p[P::kick as usize + drum];
    let throw = dice([bar * 64 + step as i64, drum as i64 + 1000 * g(P::seed) as i64, 7]);
    let want = wants(g(P::x), g(P::y), drum, step) + (throw - 0.5) * g(P::chaos) * 0.8;
    // at 0 none passes, at 1 all that ask for something
    if want <= 0.05 || want < 1.02 - density {
        return 0.0;
    }
    g(P::velocity) * (1.0 - g(P::accent) * 0.75 * (1.0 - want.min(1.0)))
}

/// What it would play: for its screen.
pub fn pattern(p: &[f64], drum: usize) -> Vec<f64> {
    (0..p[P::length as usize] as usize).map(|step| hit(p, drum, step, 0)).collect()
}

impl Processor for Drummer {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        if let Turn::Bypassed { now } = self.base.begin(cx, g(P::on) > 0.5, out) {
            if now {
                self.ends.0.clear();
            }
            self.shown = 0;
            return;
        }
        let by_key = g(P::plays) > 0.5;
        let rate = LENGTHS[g(P::rate) as usize];
        let length = g(P::length) as i64;
        let mut next = 0;
        let mut held = self.down(cx.notes);
        for at in 0..BLOCK {
            while let Some((_, end)) = self.ends.due(at + 1) {
                self.base.made.off(out, at, end.pitch);
            }
            while let Some(e) = cx.notes.get(next).filter(|e| e.at <= at) {
                next += 1;
                if self.base.ends_through(e, out) {
                    continue;
                }
                if !by_key {
                    if e.vel > 0.0 {
                        self.base.pass(e, out);
                    }
                    continue;
                }
                if e.vel > 0.0 {
                    if held == 0 && !cx.playing {
                        self.step = 0;
                        self.pulse.restart(cx, at);
                    }
                    held += 1;
                } else {
                    held = held.saturating_sub(1);
                }
            }
            if if by_key { held == 0 } else { !cx.playing } {
                self.shown = 0;
                continue;
            }
            let Some(beat) = self.pulse.tick(cx, at, rate, g(P::shuffle)) else { continue };
            let beat = if cx.playing { beat } else { self.step };
            self.step += 1;
            let (step, turn) = (beat.rem_euclid(length) as usize, beat.div_euclid(length));
            self.shown = step + 1;
            for drum in 0..4 {
                let vel = hit(p, drum, step, turn);
                if vel > 0.0 && self.ends.room() > 0 {
                    let pitch = p[P::kick_note as usize + drum] as i32;
                    self.base.made.on(out, at, pitch, vel);
                    self.ends.push(Later { left: at as f64 + (0.5 * rate / cx.per_sample).max(1.0), pitch, vel: 0.0, key: 0 });
                }
            }
        }
        self.ends.next();
        self.pulse.next(cx);
    }

    /// After the keys: the step that sounds, from 1.
    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
        said[16] = self.shown as f64;
    }
}

impl Drummer {
    /// How many keys were down before these events.
    fn down(&self, events: &[NoteEvent]) -> usize {
        (0..128u8)
            .filter(|&pitch| match events.iter().find(|e| e.pitch == pitch) {
                // the first thing that happens to it says how it was
                Some(e) => e.vel == 0.0,
                None => self.base.keys.has(pitch),
            })
            .count()
    }
}

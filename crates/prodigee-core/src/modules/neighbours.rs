use super::sampler::Reader;
use super::voices::Hall;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log, notes};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use crate::project::Module;

/// The kits of the library that it can have.
const KITS: &[&str] = &["rock", "brushes", "metal", "jazz"];
const TAKEN: &[&str] = &["the kit", "rock", "brushes", "metal", "jazz"];
const GROUPS: usize = 5;
/// The keys of each group.
const KEYS: [&[u8]; GROUPS] = [&[35, 36], &[37, 38, 40], &[26, 42, 44, 46], &[41, 43, 45, 47, 48, 50], &[49, 51, 52, 53, 57, 59]];
pub const PIECES: &[(&str, u8)] = &[
    ("Kick", 36), ("Kick 2", 35), ("Snare", 38), ("Rimshot", 40), ("Side stick", 37), ("Hat closed", 42), ("Hat pedal", 44), ("Hat open", 46), ("Tom low", 41), ("Tom low 2", 43), ("Tom mid", 45), ("Tom mid 2", 47), ("Tom high", 48), ("Tom high 2", 50),
    ("Crash", 49), ("Crash 2", 57), ("Ride", 51), ("Ride bell", 53), ("Ride 2", 59),
];
const VOICES: usize = 32;

crate::params! {
    kit: choice("Kit", "Kit", KITS, 0),
    vel: lin("Velocity", "Kit", 0.0, 1.0, 0.7, ""),
    harder: lin("Hits", "Kit", -1.0, 1.0, 0.0, ""),
    human: lin("Human", "Kit", 0.0, 1.0, 0.3, ""),
    wires: lin("Wires answer", "Kit", 0.0, 1.0, 0.2, ""),
    kick_kit: choice("Taken from", "Kick", TAKEN, 0),
    kick_tune: lin("Tune", "Kick", -12.0, 12.0, 0.0, "st"),
    kick_ring: lin("Rings", "Kick", 0.0, 1.0, 1.0, ""),
    kick_snap: lin("Attack", "Kick", -1.0, 1.0, 0.0, ""),
    kick_low: lin("Low", "Kick", -15.0, 15.0, 0.0, "dB"),
    kick_high: lin("High", "Kick", -15.0, 15.0, 0.0, "dB"),
    kick_pan: lin("Pan", "Kick", -1.0, 1.0, 0.0, ""),
    kick_over: lin("In the over", "Kick", 0.0, 1.0, 0.5, ""),
    kick_room: lin("In the room", "Kick", 0.0, 1.0, 0.35, ""),
    kick_level: lin("Level", "Kick", -60.0, 6.0, 0.0, "dB"),
    snare_kit: choice("Taken from", "Snare", TAKEN, 0),
    snare_tune: lin("Tune", "Snare", -12.0, 12.0, 0.0, "st"),
    snare_ring: lin("Rings", "Snare", 0.0, 1.0, 1.0, ""),
    snare_snap: lin("Attack", "Snare", -1.0, 1.0, 0.0, ""),
    snare_low: lin("Low", "Snare", -15.0, 15.0, 0.0, "dB"),
    snare_high: lin("High", "Snare", -15.0, 15.0, 0.0, "dB"),
    snare_pan: lin("Pan", "Snare", -1.0, 1.0, 0.0, ""),
    snare_over: lin("In the over", "Snare", 0.0, 1.0, 0.7, ""),
    snare_room: lin("In the room", "Snare", 0.0, 1.0, 0.55, ""),
    snare_level: lin("Level", "Snare", -60.0, 6.0, 0.0, "dB"),
    hats_kit: choice("Taken from", "Hats", TAKEN, 0),
    hats_tune: lin("Tune", "Hats", -12.0, 12.0, 0.0, "st"),
    hats_ring: lin("Rings", "Hats", 0.0, 1.0, 1.0, ""),
    hats_snap: lin("Attack", "Hats", -1.0, 1.0, 0.0, ""),
    hats_low: lin("Low", "Hats", -15.0, 15.0, 0.0, "dB"),
    hats_high: lin("High", "Hats", -15.0, 15.0, 0.0, "dB"),
    hats_pan: lin("Pan", "Hats", -1.0, 1.0, 0.0, ""),
    hats_over: lin("In the over", "Hats", 0.0, 1.0, 0.8, ""),
    hats_room: lin("In the room", "Hats", 0.0, 1.0, 0.25, ""),
    hats_level: lin("Level", "Hats", -60.0, 6.0, 0.0, "dB"),
    toms_kit: choice("Taken from", "Toms", TAKEN, 0),
    toms_tune: lin("Tune", "Toms", -12.0, 12.0, 0.0, "st"),
    toms_ring: lin("Rings", "Toms", 0.0, 1.0, 1.0, ""),
    toms_snap: lin("Attack", "Toms", -1.0, 1.0, 0.0, ""),
    toms_low: lin("Low", "Toms", -15.0, 15.0, 0.0, "dB"),
    toms_high: lin("High", "Toms", -15.0, 15.0, 0.0, "dB"),
    toms_pan: lin("Pan", "Toms", -1.0, 1.0, 0.0, ""),
    toms_over: lin("In the over", "Toms", 0.0, 1.0, 0.7, ""),
    toms_room: lin("In the room", "Toms", 0.0, 1.0, 0.6, ""),
    toms_level: lin("Level", "Toms", -60.0, 6.0, 0.0, "dB"),
    metal_kit: choice("Taken from", "Cymbals", TAKEN, 0),
    metal_tune: lin("Tune", "Cymbals", -12.0, 12.0, 0.0, "st"),
    metal_ring: lin("Rings", "Cymbals", 0.0, 1.0, 1.0, ""),
    metal_snap: lin("Attack", "Cymbals", -1.0, 1.0, 0.0, ""),
    metal_low: lin("Low", "Cymbals", -15.0, 15.0, 0.0, "dB"),
    metal_high: lin("High", "Cymbals", -15.0, 15.0, 0.0, "dB"),
    metal_pan: lin("Pan", "Cymbals", -1.0, 1.0, 0.0, ""),
    metal_over: lin("In the over", "Cymbals", 0.0, 1.0, 1.0, ""),
    metal_room: lin("In the room", "Cymbals", 0.0, 1.0, 0.35, ""),
    metal_level: lin("Level", "Cymbals", -60.0, 6.0, 0.0, "dB"),
    close: lin("Close", "Microphones", -60.0, 6.0, 0.0, "dB"),
    over: lin("Over", "Microphones", -60.0, 6.0, -6.0, "dB"),
    o_wide: lin("Over, wide", "Microphones", 0.0, 1.5, 1.0, ""),
    o_high: log("Over, from", "Microphones", 20.0, 1000.0, 180.0, "Hz"),
    room: lin("Room", "Microphones", -60.0, 6.0, -10.0, "dB"),
    r_far: lin("Room, far", "Microphones", 1.0, 25.0, 6.0, "m"),
    r_size: lin("Room, size", "Microphones", 0.0, 1.0, 0.4, ""),
    r_crush: lin("Room, crushed", "Microphones", 0.0, 1.0, 0.3, ""),
    b_glue: lin("Glue", "Its bus", 0.0, 1.0, 0.3, ""),
    b_beside: lin("Crushed beside", "Its bus", 0.0, 1.0, 0.0, ""),
    b_dirt: lin("Dirt", "Its bus", 0.0, 1.0, 0.1, ""),
    b_low: lin("Low", "Its bus", -12.0, 12.0, 0.0, "dB"),
    b_high: lin("High", "Its bus", -12.0, 12.0, 0.0, "dB"),
    level: lin("Level", "Its bus", -60.0, 12.0, -3.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "neighbours",
    title: "Loud Neighbours",
    about: "An acoustic kit in a room, with its microphones: `close` is each drum alone, `over` the pair over the drummer, `room` the one that is meters away, late and crushed. The drums are the recorded ones of the library (`rock`, `brushes`, `metal`, `jazz`), and each group can be taken from another kit, tuned, damped and sent more or less to each microphone. `wires answer` is the snare that buzzes when the kick and the toms sound. Then a bus that glues, crushes beside and dirties. Keys as always: kick 36, side stick 37, snare 38, rimshot 40, hats 42, 44 and 46, toms 41 to 50, crash 49 and 57, ride 51, bell 53. The other outputs have each group alone, as its close microphone.",
    color: [70, 48, 40],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[audio("out"), audio("kick"), audio("snare"), audio("hats"), audio("toms"), audio("metal")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Neighbours { voices: (0..VOICES).map(|_| None).collect(), turns: [0; 128], noise: Noise::new(77), eq: Default::default(), over: Default::default(), late: [Delay::new((sr * 0.1) as usize), Delay::new((sr * 0.1) as usize)], walls: Hall::new(sr), room: Squash::default(), glue: Squash::default(), beside: Squash::default(), bus: Default::default(), wires: 0.0, buzz: Default::default(), lights: [0.0; GROUPS], level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Next door", group: "Rock", params: "" },
    Preset { name: "The big room upstairs", group: "Rock", params: "room=-3 r_far=14 r_size=0.8 r_crush=0.6 over=-8 kick_ring=0.8 snare_low=2 b_glue=0.4 level=-6" },
    Preset { name: "They took the door off", group: "Rock", params: "kit=metal room=-6 r_far=8 r_crush=0.9 b_beside=0.6 b_dirt=0.4 kick_snap=0.5 snare_snap=0.4 kick_high=4 level=-8" },
    Preset { name: "Carpet on the walls", group: "Dry", params: "room=-60 over=-14 kick_ring=0.35 snare_ring=0.35 toms_ring=0.35 wires=0 snare_tune=-2 kick_tune=-1 b_glue=0.4" },
    Preset { name: "Tea towels", group: "Dry", params: "kit=jazz room=-24 r_far=3 over=-12 kick_ring=0.2 snare_ring=0.25 toms_ring=0.2 snare_tune=-4 toms_tune=-3 snare_high=-6 b_high=-3 b_low=2 b_dirt=0.3 level=0" },
    Preset { name: "Sticks at midnight", group: "Jazz", params: "kit=jazz over=-1 close=-6 room=-12 r_far=5 r_size=0.5 r_crush=0 b_glue=0.1 b_dirt=0 vel=0.9 level=2" },
    Preset { name: "Brushes and rain", group: "Jazz", params: "kit=brushes over=-2 close=-3 room=-9 r_size=0.6 r_crush=0.2 b_glue=0.2 vel=0.9 level=2" },
    Preset { name: "Double glazing", group: "Metal", params: "kit=metal kick_snap=0.8 kick_high=6 kick_low=2 snare_snap=0.5 toms_snap=0.4 room=-14 over=-8 b_glue=0.5 b_beside=0.3 level=-7" },
    Preset { name: "A mix of all", group: "Strange", params: "kit=rock kick_kit=metal hats_kit=jazz metal_kit=brushes toms_kit=jazz toms_tune=-3 b_beside=0.4 b_dirt=0.3 level=-5" },
    Preset { name: "Through the wall", group: "Strange", params: "close=-30 over=-40 room=6 r_far=20 r_size=1 r_crush=0.8 b_high=-12 b_low=5 level=0" },
];

/// The sounds that it takes: each group from its kit.
pub fn picks(module: &Module) -> Vec<(u8, &'static str, &'static [u8])> {
    let get = |i: usize| module.get(&PARAMS[i]) as usize;
    (0..GROUPS).map(|n| {
        let own = get(FIRST + n * EACH);
        (n as u8, KITS[if own == 0 { get(0) } else { own - 1 }.min(KITS.len() - 1)], KEYS[n])
    }).collect()
}

const FIRST: usize = P::kick_kit as usize;
const EACH: usize = P::snare_kit as usize - FIRST;

struct Voice {
    group: usize,
    zone: usize,
    read: Reader,
    key: u8,
    gain: f64,
    up: f64,
    t: f64,
    open: f64,
    stops: bool,
}

struct Neighbours {
    voices: Vec<Option<Voice>>,
    turns: [usize; 128],
    noise: Noise,
    /// The two shelves of each group, for each side.
    eq: [[[BiquadState; 2]; 2]; GROUPS],
    over: [BiquadState; 2],
    late: [Delay; 2],
    walls: Hall,
    room: Squash,
    glue: Squash,
    beside: Squash,
    bus: [[BiquadState; 2]; 2],
    wires: f64,
    buzz: [Svf; 2],
    lights: [f64; GROUPS],
    level: Ramp,
}

impl Neighbours {
    fn hit(&mut self, pitch: u8, vel: f64, p: &[f64], cx: &Context) {
        let Some(group) = KEYS.iter().position(|k| k.contains(&pitch)) else { return };
        let g = |i: P| p[i as usize];
        // it hits harder or softer, and with it goes the recording and not only the level
        let own = vel * (1.0 + self.noise.tick() * 0.08 * g(P::human));
        let vel = own.clamp(0.01, 1.0).powf((-g(P::harder)).exp2()).clamp(0.01, 1.0);
        let mine = |z: &crate::project::Zone| z.layer == group as u8 && (z.low..=z.high).contains(&pitch) && (z.soft as f64..=z.hard as f64).contains(&vel);
        let all = cx.zones.iter().filter(|z| mine(&z.0)).count();
        if all == 0 {
            return;
        }
        let turn = &mut self.turns[pitch as usize & 127];
        let Some((zone, (z, take))) = cx.zones.iter().enumerate().filter(|z| mine(&z.1.0)).nth(*turn % all) else { return };
        *turn += 1;
        for v in self.voices.iter_mut().flatten() {
            let other = cx.zones.get(v.zone).map_or(0, |z| z.0.choke);
            // a cymbal that is hit again still rings from before; the rest are damped by the stick
            if (z.choke > 0 && other == z.choke) || (v.key == pitch && group != 4) {
                v.stops = true;
            }
        }
        let free = self.voices.iter().position(Option::is_none).unwrap_or_else(|| {
            let old = |v: &Option<Voice>| v.as_ref().map_or(0.0, |v| v.t);
            (0..VOICES).max_by(|a, b| old(&self.voices[*a]).total_cmp(&old(&self.voices[*b]))).unwrap()
        });
        let gain = db(z.gain as f64) * (1.0 - g(P::vel) * (1.0 - vel.powf(1.4)));
        let up = self.noise.tick() * 0.12 * g(P::human);
        self.voices[free] = Some(Voice { group, zone, read: Reader::new(z, take, 0.0), key: pitch, gain, up, t: 0.0, open: 1.0, stops: false });
        self.lights[group] = vel;
    }
}

impl Processor for Neighbours {
    fn process(&mut self, cx: &Context, p: &[f64], _: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let mut groups = [[[0.0; BLOCK]; 2]; GROUPS];
        let mut next = 0;
        const PART: usize = 8;
        let close = pole(0.012, sr);
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let e = cx.notes[next];
                next += 1;
                if e.vel > 0.0 {
                    self.hit(e.pitch, e.vel, p, cx);
                }
            }
            for slot in &mut self.voices {
                let Some(v) = slot else { continue };
                let Some((zone, take)) = cx.zones.get(v.zone) else {
                    *slot = None;
                    continue;
                };
                let q = &p[FIRST + EACH * v.group..];
                let by = ((q[1] + v.up) / 12.0).exp2() * take.sr as f64 / sr;
                let ring = if q[2] > 0.995 { 0.0 } else { 1.0 / (0.05 * 40f64.powf(q[2]) * sr) };
                let mut ended = false;
                for i in from..from + PART {
                    let Some(y) = v.read.next(zone, take, by, 0.0, true) else {
                        ended = true;
                        break;
                    };
                    let snap = 1.0 + q[3] * 1.2 * (-v.t / 0.007).exp();
                    let k = v.gain * v.open * snap * if ring > 0.0 { (-(v.t * sr - 480.0).max(0.0) * ring).exp() } else { 1.0 };
                    v.t += 1.0 / sr;
                    if v.stops {
                        v.open -= v.open * close;
                    }
                    groups[v.group][0][i] += y[0] * k;
                    groups[v.group][1][i] += y[1] * k;
                }
                if ended || v.open < 1e-4 || (ring > 0.0 && v.t * sr * ring > 12.0) {
                    *slot = None;
                }
            }
        }
        let mut dry = [[0.0; BLOCK]; 2];
        let mut up = [[0.0; BLOCK]; 2];
        let mut far = [[0.0; BLOCK]; 2];
        for (n, sound) in groups.iter_mut().enumerate() {
            let q = &p[FIRST + EACH * n..];
            let shelves = [Biquad::shelf(-1.0, 120.0, q[4], sr), Biquad::shelf(1.0, 5000.0, q[5], sr)];
            for (side, states) in sound.iter_mut().zip(&mut self.eq[n]) {
                for (b, s) in shelves.iter().zip(states) {
                    side.iter_mut().for_each(|x| *x = b.tick(s, *x));
                }
            }
            let level = db(q[9]);
            // a microphone that is near hears one drum, and nearly from the middle
            let narrow = [0.15, 0.25, 0.5, 0.7, 0.8][n];
            let sides = [(1.0 - q[6]).min(1.0) * level, (1.0 + q[6]).min(1.0) * level];
            for i in 0..BLOCK {
                let (l, r) = (sound[0][i], sound[1][i]);
                let (mid, side) = ((l + r) * 0.5, (l - r) * 0.5);
                let near = [(mid + side * narrow) * sides[0], (mid - side * narrow) * sides[1]];
                (out[1 + n].l[i], out[1 + n].r[i]) = (near[0], near[1]);
                dry[0][i] += near[0];
                dry[1][i] += near[1];
                for (s, x) in [l * sides[0], r * sides[1]].into_iter().enumerate() {
                    up[s][i] += x * q[7];
                    far[s][i] += x * q[8];
                }
            }
        }
        // the wires of the snare, that feel the kick and the toms through the air
        let wires = g(P::wires);
        if wires > 0.0 {
            let (fast, slow) = (pole(0.002, sr), pole(0.09, sr));
            let tone = [SvfCoef::new(2300.0, 0.7, sr), SvfCoef::new(5200.0, 0.7, sr)];
            for i in 0..BLOCK {
                let push = (groups[0][0][i] + groups[3][0][i] * 1.3).abs();
                self.wires += (push - self.wires) * if push > self.wires { fast } else { slow };
                let noise = self.noise.tick() * self.wires * wires * wires;
                let y = self.buzz[0].tick(noise, &tone[0]).1 * 0.5 + self.buzz[1].tick(noise, &tone[1]).1 * 0.35;
                for s in 0..2 {
                    dry[s][i] += y * 0.5;
                    up[s][i] += y;
                    far[s][i] += y;
                }
            }
        }
        let mic = |x: f64| if x <= -59.5 { 0.0 } else { db(x) };
        let (near, over, room) = (mic(g(P::close)), mic(g(P::over)), mic(g(P::room)));
        let cut = Biquad::highpass(g(P::o_high), 0.7, sr);
        let wide = g(P::o_wide);
        // sound needs three milliseconds for each meter
        let away = (g(P::r_far) / 343.0 * sr).max(1.0);
        let crush = g(P::r_crush);
        let (attack, release) = (pole(0.003, sr), pole(0.16, sr));
        let glue = g(P::b_glue);
        let (g_attack, g_release) = (pole(0.012, sr), pole(0.14, sr));
        let beside = g(P::b_beside);
        let (b_attack, b_release) = (pole(0.001, sr), pole(0.09, sr));
        let dirt = g(P::b_dirt);
        let drive = 1.0 + 7.0 * dirt * dirt;
        let shelves = [Biquad::shelf(-1.0, 90.0, g(P::b_low), sr), Biquad::shelf(1.0, 7000.0, g(P::b_high), sr)];
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let above: [f64; 2] = std::array::from_fn(|s| cut.tick(&mut self.over[s], up[s][i]));
            let (mid, side) = ((above[0] + above[1]) * 0.5, (above[0] - above[1]) * 0.5 * wide);
            for s in 0..2 {
                self.late[s].push(far[s][i]);
            }
            // the first walls answer from each side at its own time
            let direct: [f64; 2] = std::array::from_fn(|s| {
                let k = if s == 0 { 1.0 } else { 1.07 };
                (self.late[s].read(away) + 0.6 * self.late[1 - s].read(away * 1.31 * k + 90.0) - 0.45 * self.late[s].read(away * 1.62 * k + 230.0)) * 0.7
            });
            let walls = self.walls.tick(direct, g(P::r_size));
            let mut hears: [f64; 2] = std::array::from_fn(|s| direct[s] * 0.6 + walls[s] * 1.4);
            if crush > 0.0 {
                let k = self.room.tick(hears[0].abs().max(hears[1].abs()), -14.0 - 22.0 * crush, 1.0 + 11.0 * crush, attack, release) * db(13.0 * crush);
                hears = hears.map(|x| x * k);
            }
            let mut x = [dry[0][i] * near + (mid + side) * over + hears[0] * room, dry[1][i] * near + (mid - side) * over + hears[1] * room];
            if glue > 0.0 {
                let k = self.glue.tick(x[0].abs().max(x[1].abs()), -10.0 - 8.0 * glue, 1.0 + 3.0 * glue, g_attack, g_release) * db(3.0 * glue);
                x = x.map(|x| x * k);
            }
            if beside > 0.0 {
                let k = self.beside.tick(x[0].abs().max(x[1].abs()), -32.0, 14.0, b_attack, b_release) * db(16.0) * beside * 0.7;
                x = x.map(|x| x * (1.0 + k));
            }
            for s in 0..2 {
                for (b, state) in shelves.iter().zip(&mut self.bus[s]) {
                    x[s] = b.tick(state, x[s]);
                }
                if dirt > 0.0 {
                    let hot = (x[s] * drive).tanh() / drive.powf(0.75);
                    x[s] += (hot - x[s]) * (dirt * 5.0).min(1.0);
                }
            }
            (out[0].l[i], out[0].r[i]) = (x[0] * level, x[1] * level);
        }
        self.lights.iter_mut().for_each(|l| *l *= 0.99);
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said.iter_mut().zip(&self.lights).for_each(|(s, l)| *s = *l);
    }
}

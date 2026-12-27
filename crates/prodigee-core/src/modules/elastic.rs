use super::sampler::Reader;
use super::voices::*;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use crate::project::{Looping, Zone};
use crate::take::Take;

const VOICES: usize = 12;
const GRAINS: usize = 8;
const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    plays: choice("Plays", "Slots", &["one slot", "slices", "a slot per key", "by its keys"], 0),
    slot: whole("Slot", "Slots", 1.0, 8.0, 1.0, ""),
    way: choice("Way", "Slots", &["tape", "grains", "spectral", "voice"], 2),
    start: lin("Start", "Slots", 0.0, 1.0, 0.0, ""),
    follow: choice("Together", "Slots", SWITCH, 0),
    semi: whole("Pitch", "Slots", -24.0, 24.0, 0.0, "st"),
    tune: lin("Tune", "Slots", -50.0, 50.0, 0.0, "ct"),
    speed: lin("Speed", "Time", -2.0, 4.0, 1.0, "x"),
    fit: choice("Lasts", "Time", &["free", "1/4", "1/2", "1 bar", "2 bars", "4 bars", "8 bars"], 0),
    scan: lin("Move", "Time", -1.0, 1.0, 0.0, ""),
    e_speed: lin("Env > speed", "Time", -2.0, 2.0, 0.0, "x"),
    l_scan: lin("LFO > move", "Time", 0.0, 1.0, 0.0, ""),
    size: log("Size", "Grains", 0.01, 0.5, 0.09, "s"),
    density: lin("Overlap", "Grains", 1.0, 8.0, 4.0, ""),
    jitter: lin("Jitter", "Grains", 0.0, 1.0, 0.0, ""),
    loose: lin("Detune", "Grains", 0.0, 1.0, 0.0, ""),
    spread: lin("Spread", "Grains", 0.0, 1.0, 0.3, ""),
    formant: lin("Formant", "Voice", -12.0, 12.0, 0.0, "st"),
    filter: choice("Type", "Filter", &["off", "lowpass 12", "lowpass 24", "bandpass", "highpass", "notch"], 0),
    cutoff: log("Freq", "Filter", 20.0, 18000.0, 6000.0, "Hz"),
    reso: lin("Reso", "Filter", 0.0, 1.0, 0.15, ""),
    drive: lin("Drive", "Filter", 0.0, 24.0, 0.0, "dB"),
    kbd: lin("Keyboard", "Filter", 0.0, 1.0, 0.0, ""),
    env: lin("Envelope", "Filter", -8.0, 8.0, 0.0, "oct"),
    l_cutoff: lin("LFO", "Filter", 0.0, 1.0, 0.0, ""),
    f_attack: log("Attack", "Mod env", 0.001, 10.0, 0.002, "s"),
    f_decay: log("Decay", "Mod env", 0.005, 20.0, 0.5, "s"),
    f_sustain: lin("Sustain", "Mod env", 0.0, 1.0, 0.0, ""),
    f_release: log("Release", "Mod env", 0.005, 20.0, 0.3, "s"),
    a_attack: log("Attack", "Amp env", 0.001, 10.0, 0.002, "s"),
    a_decay: log("Decay", "Amp env", 0.005, 20.0, 1.0, "s"),
    a_sustain: lin("Sustain", "Amp env", 0.0, 1.0, 1.0, ""),
    a_release: log("Release", "Amp env", 0.005, 20.0, 0.1, "s"),
    lfo: choice("Wave", "LFO", SLOW, 1),
    sync: choice("Sync", "LFO", SYNCS, 0),
    rate: log("Rate", "LFO", 0.02, 50.0, 4.0, "Hz"),
    vibrato: lin("Vibrato", "LFO", 0.0, 1.0, 0.0, ""),
    vel: lin("Velocity", "Play", 0.0, 1.0, 0.6, ""),
    keys: choice("Keys", "Play", MODES, 0),
    glide: log("Slide", "Play", 0.001, 2.0, 0.001, "s"),
    range: whole("Bend", "Play", 0.0, 24.0, 2.0, "st"),
    crush: lin("Crush", "Output", 0.0, 1.0, 0.0, ""),
    chorus: lin("Chorus", "Output", 0.0, 1.0, 0.0, ""),
    level: lin("Level", "Output", -60.0, 6.0, -3.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Time by itself", group: "Stretch", params: "" },
    Preset { name: "Two bars whatever", group: "Stretch", params: "fit=2_bars follow=on" },
    Preset { name: "Frozen", group: "Stretch", params: "speed=0 a_attack=0.3 a_release=1 l_scan=0.03 rate=0.1" },
    Preset { name: "Quarter time", group: "Stretch", params: "speed=0.25 a_attack=0.1 a_release=0.8" },
    Preset { name: "Cloud", group: "Grains", params: "way=grains speed=0.1 size=0.25 density=7 jitter=0.6 spread=1 loose=0.15 a_attack=0.5 a_release=1.5" },
    Preset { name: "Insects", group: "Grains", params: "way=grains speed=0.3 size=0.018 density=1.3 jitter=0.8 spread=1" },
    Preset { name: "Old stretch", group: "Grains", params: "way=grains speed=0.5 size=0.06 density=2 jitter=0 spread=0 crush=0.35" },
    Preset { name: "Sung keys", group: "Voice", params: "way=voice" },
    Preset { name: "Giant", group: "Voice", params: "way=voice formant=-5 semi=-12" },
    Preset { name: "Small people", group: "Voice", params: "way=voice formant=5 semi=12 chorus=0.3" },
    Preset { name: "Plain tape", group: "Tape", params: "way=tape" },
    Preset { name: "Dusty chops", group: "Tape", params: "way=tape plays=slices semi=-3 crush=0.5 filter=lowpass_12 cutoff=5000 drive=4" },
    Preset { name: "Tape that stops", group: "Tape", params: "way=tape speed=0 e_speed=1 f_decay=1.2" },
];

pub static SPEC: Spec = Spec {
    kind: "elastic",
    title: "Elastic Sampler",
    about: "Plays samples with their time apart from their pitch: the keys change the pitch and `speed` how fast it goes through them, back with less than 0 and still at 0. `way` is how: `tape` is the old one, where both go together; `grains` cuts pieces that can be small, far apart or in a cloud; `spectral` is for chords and whole mixes, and can freeze an instant; `voice` is for one voice or instrument, always in tune with the key whatever it sang, with its `formant` apart (it needs the right root). `fit` makes it last some bars of the song. `scan` moves the place by hand or by the song. Eight slots: `one slot` plays the one of `slot`; `slices` gives a key to each slice, from C2 (36), as it is; `a slot per key` puts the slots in the keys C to G of any octave; `by its keys` chooses by the keys and velocities of each. With `follow`, a new note goes on where the last one is.",
    color: [54, 84, 74],
    params: PARAMS,
    inputs: &[cv("scan_cv"), cv("speed_cv"), cv("pitch_cv"), cv("cutoff_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: true,
    zones: 8,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Elastic { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32)).collect(), lfo: Slow::new(21), shared: Shared::new(), tail: Tail::new(sr), held: [[0.0; 2]; 2], level: Ramp::default(), shown: [0.0; 2] }),
};

/// Samples of the take in each piece of the spectral way, and between them.
const LONG: usize = 2048;
const HOP: usize = LONG / 4;
const RING: usize = LONG * 4;

/// What all the voices use to work: only one does at once.
struct Shared {
    window: Vec<f64>,
    /// What is left of the start when the pieces after it come in.
    tail: Vec<f64>,
    a: [Vec<f64>; 2],
    b: [Vec<f64>; 2],
    loud: Vec<f64>,
    peaks: Vec<usize>,
}

impl Shared {
    fn new() -> Self {
        prepare_fft();
        let window: Vec<f64> = (0..LONG).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / LONG as f64).cos()).collect();
        let tail = (0..LONG).map(|i| 1.0 - (1..4).filter(|m| i >= m * HOP).map(|m| window[i - m * HOP].powi(2) / 1.5).sum::<f64>()).collect();
        let empty = || [vec![0.0; LONG], vec![0.0; LONG]];
        Shared { window, tail, a: empty(), b: empty(), loud: vec![0.0; LONG / 2 + 1], peaks: Vec::with_capacity(LONG / 2 + 1) }
    }
}

/// A phase vocoder: each piece is put after the last one with the phases that it
/// would have there. The bins around a peak keep the phases that they had among
/// them (Laroche and Dolson), and a hit starts again with its own.
struct Spectral {
    out: [Vec<f64>; 2],
    /// Direction of each bin of the last piece.
    last: [Vec<f64>; 2],
    /// Where the next piece goes, and where it is read.
    write: usize,
    read: f64,
    first: bool,
}

impl Spectral {
    fn new() -> Self {
        Spectral { out: [vec![0.0; RING], vec![0.0; RING]], last: [vec![0.0; LONG / 2 + 1], vec![0.0; LONG / 2 + 1]], write: 0, read: 0.0, first: true }
    }

    /// The start is the sample itself: no hit is as good as the true one.
    fn start(&mut self, at: f64, take: &Take, shared: &Shared) {
        self.out.iter_mut().for_each(|x| x.fill(0.0));
        let get = |x: &[f32], i: i64| usize::try_from(i).ok().and_then(|i| x.get(i)).copied().unwrap_or(0.0) as f64;
        for i in 0..LONG {
            self.out[0][i] = get(&take.left, at as i64 + i as i64) * shared.tail[i];
            self.out[1][i] = get(&take.right, at as i64 + i as i64) * shared.tail[i];
        }
        (self.write, self.read, self.first) = (HOP, 0.0, true);
    }

    fn piece(&mut self, at: f64, take: &Take, shared: &mut Shared, by: f64) {
        let Shared { window, a, b, loud, peaks, .. } = shared;
        let at = at.round() as i64;
        for (to, from) in [(&mut *a, at - HOP as i64), (&mut *b, at)] {
            let [re, im] = to;
            for i in 0..LONG {
                let k = usize::try_from(from + i as i64).unwrap_or(usize::MAX);
                re[i] = take.left.get(k).copied().unwrap_or(0.0) as f64 * window[i];
                im[i] = take.right.get(k).copied().unwrap_or(0.0) as f64 * window[i];
            }
            fft(re, im);
        }
        let half = LONG / 2;
        // the sum of both sides decides, so that what is in the middle stays there
        let middle = |x: &[Vec<f64>; 2], k: usize| {
            let n = (LONG - k) % LONG;
            let (l, r) = ([x[0][k] + x[0][n], x[1][k] - x[1][n]], [x[1][k] + x[1][n], x[0][n] - x[0][k]]);
            [l[0] + r[0], l[1] + r[1]]
        };
        let (mut before, mut now) = (0.0, 0.0);
        for (k, loud) in loud.iter_mut().enumerate() {
            let [re, im] = middle(b, k);
            *loud = re * re + im * im;
            if k > 20 {
                now += *loud;
                let [re, im] = middle(a, k);
                before += re * re + im * im;
            }
        }
        let hit = now > before * 5.0 || self.first;
        self.first = false;
        peaks.clear();
        for k in 0..=half {
            let near = &loud[k.saturating_sub(2)..(k + 3).min(half + 1)];
            if near.iter().all(|x| *x <= loud[k]) && peaks.last().is_none_or(|p| k > p + 2) {
                peaks.push(k);
            }
        }
        let mut which = 0;
        let mut turn = [1.0, 0.0];
        let mut turned = usize::MAX;
        let top = if by > 1.0 { (half as f64 / by) as usize } else { half };
        for k in 0..=half {
            while which + 1 < peaks.len() && peaks[which + 1] + peaks[which] < 2 * k {
                which += 1;
            }
            if turned != which && !peaks.is_empty() {
                turned = which;
                let p = peaks[which];
                let [re, im] = middle(a, p);
                let (x, y) = (self.last[0][p] * re + self.last[1][p] * im, self.last[1][p] * re - self.last[0][p] * im);
                let size = x.hypot(y);
                turn = if hit || size < 1e-12 { [1.0, 0.0] } else { [x / size, y / size] };
            }
            let n = (LONG - k) % LONG;
            let turned = |x: f64, y: f64| if k > top { [0.0; 2] } else { [x * turn[0] - y * turn[1], x * turn[1] + y * turn[0]] };
            let l = turned((b[0][k] + b[0][n]) * 0.5, (b[1][k] - b[1][n]) * 0.5);
            let r = turned((b[1][k] + b[1][n]) * 0.5, (b[0][n] - b[0][k]) * 0.5);
            let sum = [l[0] + r[0], l[1] + r[1]];
            let size = sum[0].hypot(sum[1]).max(1e-12);
            (self.last[0][k], self.last[1][k]) = (sum[0] / size, sum[1] / size);
            (b[0][k], b[1][k]) = (l[0] - r[1], l[1] + r[0]);
            if n != k {
                (b[0][n], b[1][n]) = (l[0] + r[1], r[0] - l[1]);
            }
        }
        let [re, im] = b;
        // turned over, the same transform goes back
        fft(im, re);
        for i in 0..LONG {
            let to = (self.write + i) % RING;
            let k = window[i] / (1.5 * LONG as f64);
            self.out[0][to] += re[i] * k;
            self.out[1][to] += im[i] * k;
        }
        self.write += HOP;
    }

    /// The next frame. `at` is where the time is, `goes` how much it advances for
    /// each frame that is read, and `by` how fast they are read.
    fn tick(&mut self, at: f64, goes: f64, by: f64, take: &Take, shared: &mut Shared) -> [f64; 2] {
        while self.read + 4.0 > self.write as f64 {
            self.piece(at + (self.write as f64 - self.read) * goes, take, shared, by);
        }
        let i = self.read as usize;
        let t = self.read - i as f64;
        let y = std::array::from_fn(|s| {
            let get = |k: usize| self.out[s][(i + RING + k - 1) % RING];
            let [a, b, c, d] = [get(0), get(1), get(2), get(3)];
            let (u, v, w) = (t + 1.0, t - 1.0, t - 2.0);
            -a * t * v * w / 6.0 + b * u * v * w / 2.0 - c * u * t * w / 2.0 + d * u * t * v / 6.0
        });
        let new = self.read + by;
        // what was read already is wiped, for the next turn of the ring
        for k in i..new as usize {
            let old = (k + RING - 2) % RING;
            (self.out[0][old], self.out[1][old]) = (0.0, 0.0);
        }
        self.read = new;
        if self.read > 1e9 {
            let turns = (self.read as usize / RING - 1) * RING;
            self.read -= turns as f64;
            self.write -= turns;
        }
        y
    }
}

#[derive(Clone, Copy, Default)]
struct Grain {
    at: f64,
    by: f64,
    /// Of its window, from 0 to 1.
    turn: f64,
    step: f64,
    sides: [f64; 2],
}

struct Voice {
    zone: usize,
    /// The part of the take that it plays, in samples of it.
    from: f64,
    to: f64,
    /// Where its time is.
    at: f64,
    tape: Option<Reader>,
    grains: [Grain; GRAINS],
    wait: f64,
    /// The last grain that started.
    newest: usize,
    noise: Noise,
    spectral: Spectral,
    amp: Adsr,
    env: Adsr,
    filters: [[Svf; 2]; 2],
    loud: f64,
    /// It goes to 0 when it gets to the end, and then it is over.
    fade: f64,
    over: bool,
}

impl Voice {
    fn new(i: u32) -> Self {
        Voice { zone: 0, from: 0.0, to: 1.0, at: 0.0, tape: None, grains: [Grain { turn: 1.0, ..Grain::default() }; GRAINS], wait: 0.0, newest: 0, noise: Noise::new(i * 1237 + 11), spectral: Spectral::new(), amp: Adsr::default(), env: Adsr::default(), filters: Default::default(), loud: 0.0, fade: 1.0, over: true }
    }
}

struct Elastic {
    keys: Keys,
    voices: Vec<Voice>,
    lfo: Slow,
    shared: Shared,
    tail: Tail,
    /// Of the lower rate of old machines.
    held: [[f64; 2]; 2],
    level: Ramp,
    /// Where the last voice is and its slot, for the screen.
    shown: [f64; 2],
}

/// The place near `at` from where a grain goes best with one that already sounds
/// and is now in `other`: without this, one takes away what the other has.
fn along(take: &Take, at: f64, other: f64) -> f64 {
    const FAR: i64 = 512;
    let x = |i: i64| usize::try_from(i).ok().and_then(|i| Some(take.left.get(i)? + take.right.get(i)?)).unwrap_or(0.0);
    let (from, now) = (at as i64, other as i64);
    let alike = |shift: i64| {
        let (mut both, mut own) = (0.0f32, 1e-9f32);
        for k in (0..1024).step_by(11) {
            let (a, b) = (x(now + k), x(from + shift + k));
            (both, own) = (both + a * b, own + b * b);
        }
        both / own.sqrt()
    };
    let best = |list: &mut dyn Iterator<Item = i64>| list.map(|s| (s, alike(s))).fold((0, f32::MIN), |a, b| if b.1 > a.1 { b } else { a }).0;
    let near = best(&mut (-FAR..=FAR).step_by(6));
    at.floor() + best(&mut (near - 5..=near + 5)) as f64 + other.fract()
}

/// Where the hit of this turn of a voice is: the loudest point near `at`.
fn pulse(take: &Take, at: f64, period: f64) -> f64 {
    let from = (at - period * 0.5).max(0.0) as usize;
    let to = ((at + period * 0.5) as usize).min(take.left.len());
    (from..to).max_by(|&a, &b| (take.left[a] + take.right[a]).total_cmp(&(take.left[b] + take.right[b]))).unwrap_or(from) as f64
}

impl Processor for Elastic {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let plays = g(P::plays) as usize;
        let way = g(P::way) as usize;
        let lfo = self.lfo.follow(g(P::lfo) as usize, g(P::sync), g(P::rate), cx);
        let up = g(P::semi) + g(P::tune) / 100.0 + cx.bend * g(P::range) / 2.0 + inputs.cv(2) + lfo * (g(P::vibrato) + cx.wheel * 0.3).powi(2) * 4.0;
        let (count, mode) = mode(g(P::keys), VOICES);
        let amp = adsr(&p[P::a_attack as usize..], sr);
        let env = adsr(&p[P::f_attack as usize..], sr / PART as f64);
        let fit = [0.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0][g(P::fit) as usize] * cx.step_seconds;
        let mut both = [[0.0; BLOCK]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let e = cx.notes[next];
                next += 1;
                let key = e.pitch as usize;
                let zone = match plays {
                    0 | 1 => g(P::slot) as usize - 1,
                    2 => [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6][key % 12],
                    _ => cx.zones.iter().position(|(z, _)| (z.low as usize..=z.high as usize).contains(&key) && e.vel as f32 >= z.soft && e.vel as f32 <= z.hard).unwrap_or(usize::MAX),
                };
                let last = self.keys.keys.iter().enumerate().filter(|(_, k)| k.gate).max_by_key(|(_, k)| k.age).map(|(i, _)| (self.voices[i].zone, self.voices[i].at));
                let voices = &mut self.voices;
                let Some(i) = self.keys.hear(&e, count, mode, |i| if voices[i].over { 0.0 } else { voices[i].amp.level }) else { continue };
                let v = &mut voices[i];
                let Some((z, take)) = cx.zones.get(zone) else {
                    v.over = true;
                    continue;
                };
                let n = take.left.len() as f64;
                let (mut a, mut b) = (z.start as f64, z.end as f64);
                if plays == 1 {
                    let mut all = z.slices.iter().map(|x| *x as f64).filter(|x| *x >= a && *x < b);
                    let Some(slice) = key.checked_sub(36) else { v.over = true; continue };
                    let end = b;
                    match all.nth(slice) {
                        Some(x) => (a, b) = (x, all.next().unwrap_or(end)),
                        None if slice == 0 => {}
                        None => {
                            v.over = true;
                            continue;
                        }
                    }
                }
                (v.zone, v.from, v.to) = (zone, a * n, (b * n).max(a * n + 2.0));
                let shift = g(P::start) * (v.to - v.from) * 0.999;
                v.at = if (g(P::speed) < 0.0) != z.reverse { v.to - 1.0 - shift } else { v.from + shift };
                if g(P::follow) > 0.5 && let Some((_, at)) = last.filter(|l| l.0 == zone) {
                    v.at = at.clamp(v.from, v.to - 1.0);
                }
                v.tape = None;
                (v.fade, v.over) = (1.0, false);
                v.wait = 0.0;
                v.grains.iter_mut().for_each(|g| g.turn = 1.0);
                if way == 2 {
                    v.spectral.start(v.at, take, &self.shared);
                }
                if v.amp.level < 1e-3 {
                    v.filters = Default::default();
                }
                v.loud = 1.0 - g(P::vel) * (1.0 - e.vel * e.vel);
                v.amp.trigger();
                v.env.trigger();
            }
            self.keys.slide(g(P::glide), sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if v.over || !key.gate && v.amp.level < 1e-5 {
                    continue;
                }
                let Some((z, take)) = cx.zones.get(v.zone) else {
                    v.over = true;
                    continue;
                };
                let ratio = take.sr as f64 / sr;
                let pitch = up + if plays == 0 || plays == 3 { key.pitch - z.root as f64 } else { 0.0 };
                let by = (ratio * (pitch / 12.0).exp2()).clamp(0.001, 32.0);
                let e = v.env.tick(key.gate, &env);
                let long = v.to - v.from;
                let mut speed = if fit > 0.0 { long / take.sr as f64 / fit * g(P::speed).signum() } else { g(P::speed) };
                speed += e * g(P::e_speed) + inputs.cv(1);
                let speed = speed * if z.reverse { -1.0 } else { 1.0 };
                let moved = (g(P::scan) + inputs.cv(0) + lfo * g(P::l_scan)) * long;
                let (inside, edge) = (v.from, v.to);
                // what goes out of one end comes in by the other
                let place = |at: f64| inside + (at + moved - inside).rem_euclid(edge - inside);
                let octaves = e * g(P::env) + (key.pitch - 60.0) / 12.0 * g(P::kbd) + (lfo * g(P::l_cutoff) + inputs.cv(3)) * 4.0;
                let cutoff = (g(P::cutoff) * octaves.exp2()).clamp(20.0, 19000.0);
                let coef = SvfCoef::new(cutoff, 0.6 * 25f64.powf(g(P::reso)), sr);
                let flat = SvfCoef::new(cutoff, 0.6, sr);
                let (kind, drive) = (g(P::filter) as usize, db(g(P::drive)));
                let gain = v.loud * db(z.gain as f64);
                let pan = z.pan as f64;
                let sides = [gain * (1.0 - pan).min(1.0), gain * (1.0 + pan).min(1.0)];
                let looped = z.looping != Looping::Off && (z.looping != Looping::Held || key.gate) && plays != 1;
                let (loop_from, loop_to) = (z.loop_start as f64 * take.left.len() as f64, z.loop_end as f64 * take.left.len() as f64);
                let octave = by.log2().ceil().max(0.0) as usize;
                // of the voice: the turns that it had and that it will have
                let period = take.sr as f64 / hertz(z.root as f64);
                let turn = sr / hertz(z.root as f64 + pitch);
                let throat = ratio * (g(P::formant) / 12.0).exp2();
                let part = Zone { take: String::new(), slices: Vec::new(), start: (v.from / take.left.len() as f64) as f32, end: (v.to / take.left.len() as f64) as f32, reverse: speed < 0.0, looping: if looped { z.looping } else { Looping::Off }, ..*z };
                for i in from..from + PART {
                    let y = match way {
                        0 => {
                            let by = by * speed.abs();
                            let reader = v.tape.get_or_insert_with(|| {
                                let mut r = Reader::new(&part, take, 0.0);
                                r.at = v.at;
                                r
                            });
                            let y = reader.next(&part, take, by.max(1e-9), 0.1, key.gate);
                            v.at = reader.at;
                            y.unwrap_or_else(|| {
                                v.over = true;
                                [0.0; 2]
                            })
                        }
                        2 => v.spectral.tick(place(v.at), speed * ratio / by, by, take, &mut self.shared),
                        _ => {
                            v.wait -= 1.0;
                            if v.wait <= 0.0 && let Some(free) = v.grains.iter().position(|g| g.turn >= 1.0) {
                                let last = v.grains[v.newest];
                                v.newest = free;
                                let grain = &mut v.grains[free];
                                let mut throw = || v.noise.tick();
                                if way == 1 {
                                    let size = g(P::size) * sr;
                                    let by = by * (throw() * g(P::loose).powi(2)).exp2();
                                    let at = place(v.at);
                                    let at = if last.turn < 1.0 && last.at < take.left.len() as f64 { along(take, at, last.at) } else { at };
                                    let at = (at + throw() * g(P::jitter).powi(2) * size * ratio * 2.0).max(0.0);
                                    let pan = throw() * g(P::spread);
                                    let k = 2.0 / g(P::density).max(2.0).powf(0.85);
                                    // the first one is open from its start, so that the hit is heard
                                    let turn = if v.wait > -1.5 && v.amp.level < 0.02 { 0.5 } else { 0.0 };
                                    *grain = Grain { at, by: by * if speed < 0.0 { -1.0 } else { 1.0 }, turn, step: 1.0 / size, sides: [k * (1.0 - pan).min(1.0), k * (1.0 + pan).min(1.0)] };
                                    v.wait += size / g(P::density) * (1.0 + throw() * g(P::jitter) * 0.5) * if turn > 0.0 { 0.5 } else { 1.0 };
                                } else {
                                    let size = (2.0 * period / throat).min(turn * GRAINS as f64 * 0.95);
                                    let at = pulse(take, place(v.at), period) - size * 0.5 * throat;
                                    let k = (turn / size * 2.0).min(1.4);
                                    *grain = Grain { at, by: throat, turn: 0.0, step: 1.0 / size, sides: [k; 2] };
                                    v.wait += turn;
                                }
                                v.wait = v.wait.max(-1.0);
                            }
                            let octave = if way == 3 { throat.log2().ceil().max(0.0) as usize } else { octave };
                            let mut y = [0.0; 2];
                            for grain in v.grains.iter_mut().filter(|g| g.turn < 1.0) {
                                let window = 0.5 - 0.5 * sine(grain.turn + 0.25);
                                let x = if grain.at < take.left.len() as f64 { take.read_octave(octave, grain.at / take.sr as f64) } else { [0.0; 2] };
                                (0..2).for_each(|s| y[s] += x[s] * window * grain.sides[s]);
                                grain.at += grain.by;
                                grain.turn += grain.step;
                            }
                            y
                        }
                    };
                    if way != 0 {
                        v.at += speed * ratio;
                        if looped && speed > 0.0 && v.at >= loop_to && loop_to > loop_from + 1.0 {
                            v.at -= loop_to - loop_from;
                        } else if looped && speed < 0.0 && v.at < loop_from && loop_to > loop_from + 1.0 {
                            v.at += loop_to - loop_from;
                        } else if v.at >= v.to || v.at < v.from {
                            // it ends as if the key went up, but at once
                            v.at = v.at.clamp(v.from, v.to - 1.0);
                            v.fade *= 0.99;
                            if v.fade < 1e-4 {
                                v.over = true;
                            }
                        }
                    }
                    let level = v.amp.tick(key.gate, &amp);
                    for s in 0..2 {
                        let mut x = y[s];
                        if drive > 1.001 {
                            x = (x * drive).tanh() / drive.sqrt();
                        }
                        let [a, b] = &mut v.filters[s];
                        let x = match kind {
                            0 => x,
                            1 => a.tick(x, &coef).0,
                            2 => b.tick(a.tick(x, &flat).0, &coef).0,
                            3 => a.tick(x, &coef).1,
                            4 => a.tick(x, &coef).2,
                            _ => {
                                let (low, _, high) = a.tick(x, &coef);
                                low + high
                            }
                        };
                        both[s][i] += x * level * sides[s] * v.fade;
                    }
                    if v.over {
                        break;
                    }
                }
                self.shown = [place(v.at) / take.left.len() as f64, v.zone as f64 + 1.0];
            }
        }
        if self.voices.iter().zip(&self.keys.keys).all(|(v, k)| v.over || !k.gate && v.amp.level < 1e-5) {
            self.shown = [0.0; 2];
        }
        let crush = g(P::crush);
        if crush > 0.0 {
            // fewer bits, and fewer times per second
            let bits = (15.0 - 9.0 * crush).exp2();
            let step = (sr.min(48000.0) * 0.12f64.powf(crush) / sr).min(1.0);
            for i in 0..BLOCK {
                self.held[1][0] += step;
                if self.held[1][0] >= 1.0 {
                    self.held[1][0] -= 1.0;
                    self.held[0] = [both[0][i], both[1][i]].map(|x| (x * bits).round() / bits);
                }
                (both[0][i], both[1][i]) = (self.held[0][0], self.held[0][1]);
            }
        }
        if g(P::chorus) > 0.0 {
            self.tail.chorus(&mut both, 0.6, g(P::chorus), sr);
        }
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }

    /// Where it is, in parts of the sample, and in which slot.
    fn tell(&self, said: &mut [f64; SAID]) {
        said[..2].copy_from_slice(&self.shown);
    }
}

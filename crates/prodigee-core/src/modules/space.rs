use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::f64::consts::TAU;
use std::sync::LazyLock;

const SPACES: &[&str] = &["my sample", "concert hall", "stone church", "wooden room", "small booth", "stairwell", "steel plate", "spring", "car park", "tunnel", "forest", "reversed", "cloud"];
/// The length of the long parts, and how many there are at most.
const LONG: usize = 2048;
const HEAD: usize = 2 * LONG;
const MOST: usize = 144;

crate::params! {
    space: choice("Space", "Space", SPACES, 1),
    size: log("Size", "Space", 0.5, 2.0, 1.0, "x"),
    length: lin("Length", "Space", 0.05, 1.0, 1.0, ""),
    decay: lin("Decay", "Space", 0.0, 1.0, 0.0, ""),
    skip: lin("Start", "Space", 0.0, 0.9, 0.0, ""),
    reverse: choice("Reverse", "Space", &["off", "on"], 0),
    predelay: lin("Predelay", "Space", 0.0, 0.25, 0.0, "s"),
    low: log("Low cut", "Tone", 10.0, 1000.0, 40.0, "Hz"),
    high: log("High cut", "Tone", 1000.0, 20000.0, 16000.0, "Hz"),
    bass: lin("Bass", "Tone", -12.0, 12.0, 0.0, "dB"),
    treble: lin("Treble", "Tone", -12.0, 12.0, 0.0, "dB"),
    width: lin("Width", "Output", 0.0, 1.5, 1.0, ""),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.3, ""),
}

pub static SPEC: Spec = Spec {
    kind: "space",
    title: "Convolution Space",
    about: "Puts the sound in a place by its response: twelve that come with it, all calculated, or any sample (`space` at `my sample`), be it the clap of a room, a cabinet or anything strange. `size` makes it longer and darker, `length` cuts it, `decay` makes it fade sooner, `skip` leaves out its start and `reverse` turns it over. It has no latency, and up to 6 seconds.",
    color: [48, 62, 96],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Orchestra", group: "Places", params: "space=concert_hall" },
        Preset { name: "Church", group: "Places", params: "space=stone_church predelay=0.02" },
        Preset { name: "Drum room", group: "Places", params: "space=wooden_room mix=0.25" },
        Preset { name: "Spring box", group: "Machines", params: "space=spring low=200 high=5000" },
        Preset { name: "Plate for voices", group: "Machines", params: "space=steel_plate predelay=0.03 low=180 mix=0.2" },
        Preset { name: "Swallowed", group: "Strange", params: "space=reversed mix=0.5" },
        Preset { name: "Inside a cloud", group: "Strange", params: "space=cloud size=1.6 mix=0.5" },
    ],
    sampler: true,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| {
        LazyLock::force(&RESPONSES);
        let set = || vec![[0.0; 4 * LONG]; MOST];
        Box::new(Space {
            head: Convolver::new(HEAD),
            now: set(),
            next: set(),
            past: set(),
            parts: 0,
            next_parts: 0,
            at: 0,
            tick: 0,
            into: Box::new([[0.0; 2 * LONG]; 2]),
            sum: Box::new([[0.0; 2 * LONG]; 2]),
            from: Box::new([[0.0; LONG]; 2]),
            loaded: [f64::NAN; 7],
            loading: None,
            wet: 0.0,
            line: std::array::from_fn(|_| Delay::new((sr * 0.26) as usize)),
            tones: Default::default(),
            level: Ramp::default(),
        })
    },
};

const RATE: f64 = 48000.0;

/// The responses that come with it, one after another as in `SPACES`.
static RESPONSES: LazyLock<Vec<[Vec<f32>; 2]>> = LazyLock::new(|| {
    std::thread::scope(|scope| {
        let jobs: Vec<_> = (1..SPACES.len()).map(|i| scope.spawn(move || response(i))).collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    })
});

/// How a place answers: its walls first, and then a tail whose lows, middles
/// and highs fade each in its time.
fn response(which: usize) -> [Vec<f32>; 2] {
    // seconds of the lows, the middles and the highs; when the tail starts; the
    // walls: how many and up to where; how loud they are
    let (times, start, walls, until, loud): ([f64; 3], f64, usize, f64, f64) = match which {
        1 => ([2.6, 2.2, 1.0], 0.035, 26, 0.12, 0.9),
        2 => ([5.6, 4.6, 1.5], 0.05, 18, 0.16, 0.6),
        3 => ([0.55, 0.6, 0.4], 0.008, 34, 0.05, 1.1),
        4 => ([0.18, 0.2, 0.16], 0.002, 24, 0.018, 1.2),
        5 => ([1.8, 2.0, 1.3], 0.012, 40, 0.11, 1.4),
        6 => ([2.4, 2.6, 1.7], 0.0, 0, 0.0, 0.0),
        8 => ([3.8, 3.0, 1.1], 0.03, 30, 0.2, 1.0),
        9 => ([4.5, 3.4, 0.9], 0.02, 60, 0.6, 1.2),
        10 => ([0.5, 0.7, 0.8], 0.04, 90, 0.5, 1.5),
        12 => ([4.8, 4.8, 3.2], 0.0, 0, 0.0, 0.0),
        _ => ([1.6, 1.6, 1.0], 0.0, 0, 0.0, 0.0),
    };
    let long = times.iter().fold(0.0f64, |a, b| a.max(*b)).min(5.0);
    let n = (long * 1.1 * RATE) as usize;
    let mut sides = [0u32, 1].map(|side| {
        let mut noise = Noise::new(which as u32 * 977 + side * 5501 + 3);
        let (mut low, mut high) = (Svf::default(), Svf::default());
        let (cl, ch) = (SvfCoef::new(350.0, 0.6, RATE), SvfCoef::new(3500.0, 0.6, RATE));
        let mut y = vec![0.0f64; n];
        if which == 7 {
            // a spring: each turn is a chirp whose lows come later
            let mut dice = Noise::new(side * 31 + 9);
            for turn in 0..34 {
                let at = 0.033 * (turn as f64 + 1.0) * (1.0 + 0.02 * dice.tick());
                let level = 0.86f64.powi(turn) * if turn % 2 == 0 { 1.0 } else { -1.0 };
                let spread = 0.012 * (turn as f64 + 1.0);
                let count = (spread * RATE) as usize;
                let mut phase = 0.0;
                for i in 0..count {
                    let t = i as f64 / count as f64;
                    phase += (4600.0 * (1.0 - t).powf(1.6) + 90.0) / RATE;
                    let k = (at * RATE) as usize + i;
                    if k < n {
                        y[k] += (phase * TAU).sin() * level * (t * 12.0).min(1.0) * (1.0 - t).powf(0.4) / (count as f64).sqrt() * 9.0;
                    }
                }
            }
            return y;
        }
        for (i, y) in y.iter_mut().enumerate() {
            let t = i as f64 / RATE;
            let x = noise.tick();
            let (l, ..) = low.tick(x, &cl);
            let (.., h) = high.tick(x, &ch);
            let m = x - l - h;
            let fade = |time: f64| (-6.9 * t / time).exp();
            // it thickens little by little
            let rise = if t < start { 0.0 } else { ((t - start) / (0.01 + until * 0.8)).min(1.0) };
            let rise = if which == 12 { (t / 1.2).min(1.0).powi(2) } else { rise };
            *y = (l * 1.6 * fade(times[0]) + m * fade(times[1]) + h * 0.8 * fade(times[2])) * rise * 0.12;
        }
        let mut dice = Noise::new(which as u32 * 131 + side * 17 + 1);
        for wall in 0..walls {
            let place = ((wall as f64 + 1.0 + dice.tick() * 0.6) / walls as f64).max(0.02).powf(0.75) * until;
            let level = loud * (0.25 + 0.75 * (dice.tick() * 0.5 + 0.5)) / (1.0 + place * 45.0) * if dice.tick() > 0.0 { 1.0 } else { -1.0 };
            // each wall keeps some of the highs
            let soft = 1.5 + 5.0 * (dice.tick() * 0.5 + 0.5) + place * 40.0;
            let k = (place * RATE) as usize;
            for i in 0..(soft * 4.0) as usize {
                if let Some(y) = y.get_mut(k + i) {
                    *y += level * (-(i as f64) / soft).exp() / soft.sqrt();
                }
            }
        }
        if which == 11 {
            y.reverse();
        }
        y
    });
    if [6, 12].contains(&which) {
        // a plate starts at once
        sides.iter_mut().for_each(|y| y[..64].iter_mut().enumerate().for_each(|(i, y)| *y *= i as f64 / 64.0));
    }
    sides.map(|y| y.into_iter().map(|x| x as f32).collect())
}

struct Space {
    head: Convolver,
    /// The rest of the response, in long parts: real and imaginary of the left,
    /// and of the right.
    now: Vec<[f64; 4 * LONG]>,
    next: Vec<[f64; 4 * LONG]>,
    past: Vec<[f64; 4 * LONG]>,
    parts: usize,
    next_parts: usize,
    at: usize,
    /// Blocks since the last long part.
    tick: usize,
    into: Box<[[f64; 2 * LONG]; 2]>,
    sum: Box<[[f64; 2 * LONG]; 2]>,
    from: Box<[[f64; LONG]; 2]>,
    /// With what the present one was made, and the part that comes now of the next.
    loaded: [f64; 7],
    loading: Option<Load>,
    /// While one takes over from the other it is silent.
    wet: f64,
    line: [Delay; 2],
    tones: [[BiquadState; 4]; 2],
    level: Ramp,
}

#[derive(Clone, Copy)]
struct Load {
    part: usize,
    power: f64,
    gain: f64,
    done: bool,
}

/// A frame of the response, as it is asked for.
struct Shape<'a> {
    left: &'a [f32],
    right: &'a [f32],
    /// Frames of the response for each one of the engine.
    step: f64,
    from: f64,
    n: usize,
    fade: f64,
    reverse: bool,
}

impl Shape<'_> {
    fn get(&self, i: usize) -> [f64; 2] {
        if i >= self.n {
            return [0.0; 2];
        }
        let t = i as f64 / self.n as f64;
        let k = if self.reverse { self.n - 1 - i } else { i };
        let at = self.from + k as f64 * self.step;
        let (j, x) = (at as usize, at.fract());
        let get = |s: &[f32]| {
            let a = s.get(j).copied().unwrap_or(0.0) as f64;
            a + (s.get(j + 1).copied().unwrap_or(0.0) as f64 - a) * x
        };
        // the cut does not click
        let k = (-self.fade * t).exp() * ((1.0 - t) * self.n as f64 / 400.0).min(1.0);
        [get(self.left) * k, get(self.right) * k]
    }
}

impl Space {
    /// A long part of the response, transformed.
    fn long(shape: &Shape, part: usize, gain: f64, to: &mut [f64; 4 * LONG]) {
        let (mut re, mut im) = ([0.0; 2 * LONG], [0.0; 2 * LONG]);
        for i in 0..LONG {
            let [l, r] = shape.get(HEAD + part * LONG + i);
            (re[i], im[i]) = (l * gain, r * gain);
        }
        fft(&mut re, &mut im);
        apart(&re, &im, to);
    }
}

/// Two real signals that went together in a transform.
fn apart(re: &[f64], im: &[f64], to: &mut [f64; 4 * LONG]) {
    let n = 2 * LONG;
    for k in 0..LONG {
        let m = (n - k) % n;
        to[k] = (re[k] + re[m]) * 0.5;
        to[LONG + k] = (im[k] - im[m]) * 0.5;
        to[2 * LONG + k] = (im[k] + im[m]) * 0.5;
        to[3 * LONG + k] = (re[m] - re[k]) * 0.5;
    }
    // the last one, which is real, in the place of the imaginary part of the first
    (to[LONG], to[3 * LONG]) = (re[LONG], im[LONG]);
}

impl Processor for Space {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        const TICKS: usize = LONG / BLOCK;
        let g = |i: P| p[i as usize];
        let (l, r) = inputs.audio(0);
        let which = g(P::space) as usize;
        let none: &[f32] = &[];
        let (left, right, rate) = match which {
            0 => cx.sample.map_or((none, none, RATE), |t| (&t.left[..], &t.right[..], t.sr as f64)),
            n => (&RESPONSES[n - 1][0][..], &RESPONSES[n - 1][1][..], RATE),
        };
        let want = [which as f64 + left.len() as f64 * 100.0, g(P::size), g(P::length), g(P::decay), g(P::skip), g(P::reverse), left.get(left.len() / 3).copied().unwrap_or(0.0) as f64];
        if want != self.loaded && self.loading.is_none_or(|l| !l.done) {
            // from the start, also if it was at the middle of another one
            self.loaded = want;
            self.loading = Some(Load { part: 0, power: 0.0, gain: 1.0, done: false });
        }
        if let Some(mut load) = self.loading.filter(|l| !l.done) {
            let whole = left.len() as f64;
            let from = whole * g(P::skip);
            let step = rate / cx.sr / g(P::size);
            let n = (((whole - from) * g(P::length) / step) as usize).min(HEAD + MOST * LONG);
            let shape = Shape { left, right, step, from, n, fade: g(P::decay) * 9.0, reverse: g(P::reverse) > 0.5 };
            // first how loud it is, a piece in each block
            const PIECES: usize = 16;
            let heads = HEAD / BLOCK;
            if load.part < PIECES {
                let some = (0..n / PIECES).step_by(4).map(|i| shape.get(load.part + i * PIECES)).map(|[l, r]| l * l + r * r).sum::<f64>();
                load.power += some * 2.0 * PIECES as f64 / PIECES as f64;
                if load.part == PIECES - 1 {
                    load.gain = 1.0 / (load.power * 2.0).max(1e-9).sqrt();
                }
            } else if load.part < PIECES + heads {
                let part = load.part - PIECES;
                let mut taps = [[0.0; BLOCK]; 4];
                for i in 0..BLOCK {
                    let [l, r] = shape.get(part * BLOCK + i);
                    (taps[0][i], taps[1][i]) = (l * load.gain, r * load.gain);
                }
                self.head.load(part, &taps, false);
            } else {
                let part = load.part - PIECES - heads;
                self.next_parts = n.saturating_sub(HEAD).div_ceil(LONG).min(MOST);
                if part < self.next_parts {
                    Self::long(&shape, part, load.gain, &mut self.next[part]);
                } else {
                    load.done = true;
                }
            }
            load.part += 1;
            self.loading = Some(load);
        }
        let ready = self.loading.is_some_and(|l| l.done);
        if ready && self.wet < 1e-3 && self.tick == 0 {
            self.head.change();
            std::mem::swap(&mut self.now, &mut self.next);
            self.parts = self.next_parts;
            self.sum.iter_mut().for_each(|s| s.fill(0.0));
            self.loading = None;
        }
        // what goes in, late if it is asked for
        let late = g(P::predelay) * cx.sr;
        let mut x = [[0.0; BLOCK]; 2];
        for i in 0..BLOCK {
            for (s, y) in [l[i], r[i]].into_iter().enumerate() {
                self.line[s].push(y);
                x[s][i] = self.line[s].read(late);
            }
        }
        let place = LONG + self.tick * BLOCK;
        for (into, x) in self.into.iter_mut().zip(&x) {
            into[place..place + BLOCK].copy_from_slice(x);
        }
        let mut wet: [[f64; BLOCK]; 2] = std::array::from_fn(|s| std::array::from_fn(|i| self.from[s][self.tick * BLOCK + i]));
        if self.head.ready {
            self.head.tick(&mut x);
            for s in 0..2 {
                for i in 0..BLOCK {
                    wet[s][i] += x[s][i];
                }
            }
        }
        // the long parts: they are multiplied a few in each block
        let first = self.tick * MOST.div_ceil(TICKS);
        for i in first..(first + MOST.div_ceil(TICKS)).min(self.parts) {
            let x = &self.past[(self.at + MOST - i) % MOST];
            let h = &self.now[i];
            for s in 0..2 {
                let (xr, xi) = x[2 * s * LONG..][..2 * LONG].split_at(LONG);
                let (hr, hi) = h[2 * s * LONG..][..2 * LONG].split_at(LONG);
                let (sr, si) = self.sum[s].split_at_mut(LONG);
                let last = si[0] + xi[0] * hi[0];
                let zero = sr[0] + xr[0] * hr[0];
                for k in 0..LONG {
                    sr[k] += xr[k] * hr[k] - xi[k] * hi[k];
                    si[k] += xr[k] * hi[k] + xi[k] * hr[k];
                }
                (sr[0], si[0]) = (zero, last);
            }
        }
        self.tick += 1;
        if self.tick == TICKS {
            self.tick = 0;
            let n = 2 * LONG;
            let (mut re, mut im) = ([0.0; 2 * LONG], [0.0; 2 * LONG]);
            for k in 0..=LONG {
                let part = |s: usize| if k == 0 { (self.sum[s][0], 0.0) } else if k == LONG { (self.sum[s][LONG], 0.0) } else { (self.sum[s][k], self.sum[s][LONG + k]) };
                let ((ar, ai), (br, bi)) = (part(0), part(1));
                (re[k], im[k]) = (ar - bi, -(ai + br));
                if k > 0 && k < LONG {
                    (re[n - k], im[n - k]) = (ar + bi, ai - br);
                }
            }
            fft(&mut re, &mut im);
            let k = 1.0 / n as f64;
            for i in 0..LONG {
                (self.from[0][i], self.from[1][i]) = (re[LONG + i] * k, -im[LONG + i] * k);
            }
            self.sum.iter_mut().for_each(|s| s.fill(0.0));
            // and what came in goes to the past
            re.copy_from_slice(&self.into[0]);
            im.copy_from_slice(&self.into[1]);
            fft(&mut re, &mut im);
            self.at = (self.at + 1) % MOST;
            apart(&re, &im, &mut self.past[self.at]);
            for into in self.into.iter_mut() {
                into.copy_within(LONG.., 0);
            }
        }
        let filters = [Biquad::highpass(g(P::low), 0.7, cx.sr), Biquad::lowpass(g(P::high).min(cx.sr * 0.45), 0.7, cx.sr), Biquad::shelf(1.0, 250.0, g(P::bass), cx.sr), Biquad::shelf(-1.0, 4000.0, g(P::treble), cx.sr)];
        // at their ends the filters are not there
        let used = [g(P::low) > 10.5, g(P::high) < 19900.0, g(P::bass) != 0.0, g(P::treble) != 0.0];
        let mix = g(P::mix);
        let goal = if ready || !self.head.ready { 0.0 } else { 1.0 };
        let quick = pole(0.008, cx.sr);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            self.wet += (goal - self.wet) * quick;
            let mut y = [wet[0][i], wet[1][i]];
            for (y, states) in y.iter_mut().zip(&mut self.tones) {
                for ((f, state), _) in filters.iter().zip(states).zip(used).filter(|(_, used)| *used) {
                    *y = f.tick(state, *y);
                }
            }
            let (mid, side) = ((y[0] + y[1]) * 0.5, (y[0] - y[1]) * 0.5 * g(P::width));
            let k = level * mix * self.wet;
            (out[0].l[i], out[0].r[i]) = (l[i] * (1.0 - mix) + (mid + side) * k, r[i] * (1.0 - mix) + (mid - side) * k);
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[0] = self.parts as f64;
    }
}

use crate::catalog::{Place, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Delay, Dry, Hold, Limiter, Ramp, Squash, TruePeak, db, pole, to_db};
use crate::engine::{BLOCK, Context, Frame, Inputs, Processor, SAID, Signal};
use crate::modules::channel::{SENDS, SOURCE, Spot};
use crate::surround::{self, Binaural, FEEDS, FORMATS, LFE, PAIRS};

const ATTACKS: [f64; 6] = [0.0001, 0.0003, 0.001, 0.003, 0.01, 0.03];
/// The last one is by itself: quick after a peak, slow after a long part.
const RELEASES: [f64; 5] = [0.1, 0.3, 0.6, 1.2, 0.09];
const RATIOS: [f64; 5] = [2.0, 4.0, 10.0, 1.5, 3.0];

crate::params! {
    comp_on: choice("On", "Bus compressor", &["off", "on"], 0),
    comp_ratio: choice("Ratio", "Bus compressor", &["2:1", "4:1", "10:1", "1.5:1", "3:1"], 0),
    comp_attack: choice("Attack", "Bus compressor", &["0.1 ms", "0.3 ms", "1 ms", "3 ms", "10 ms", "30 ms"], 4),
    comp_release: choice("Release", "Bus compressor", &["0.1 s", "0.3 s", "0.6 s", "1.2 s", "auto"], 0),
    comp_threshold: lin("Thresh", "Bus compressor", -40.0, 0.0, -12.0, "dB"),
    comp_makeup: lin("Makeup", "Bus compressor", 0.0, 15.0, 0.0, "dB"),
    comp_cut: log("Low cut", "Bus compressor", 20.0, 300.0, 20.0, "Hz"),
    comp_mix: lin("Mix", "Bus compressor", 0.0, 1.0, 1.0, ""),
    return1: lin("1", "Returns", -60.0, 6.0, 0.0, "dB"),
    return2: lin("2", "Returns", -60.0, 6.0, 0.0, "dB"),
    return3: lin("3", "Returns", -60.0, 6.0, 0.0, "dB"),
    return4: lin("4", "Returns", -60.0, 6.0, 0.0, "dB"),
    return5: lin("5", "Returns", -60.0, 6.0, 0.0, "dB"),
    return6: lin("6", "Returns", -60.0, 6.0, 0.0, "dB"),
    return7: lin("7", "Returns", -60.0, 6.0, 0.0, "dB"),
    return8: lin("8", "Returns", -60.0, 6.0, 0.0, "dB"),
    format: choice("Format", "Speakers", FORMATS, 0),
    monitor: choice("Heard in", "Speakers", &["speakers", "headphones"], 0),
    around: lin("Around", "Speakers", 0.0, 1.0, 0.3, ""),
    volume: lin("Master", "Master", -60.0, 6.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "output",
    title: "Master Section",
    about: "The master of the desk, always there with the id `out`. It adds all the channels by itself, plus the returns of the effects, and passes them through the bus compressor, which glues the mix (on in a new song: 1 to 4 dB are enough; `comp_cut` keeps the kick from moving it, `comp_mix` leaves some of the sound as it was), the master fader and a safety limiter at -0.3 dB of true peak. A shared effect: out.send1 -> effect.in, effect.out -> out.return1, with the effect at mix 1, and then `send1` of each channel. Effects for the whole mix go after the bus compressor: out.insert_send -> effect.in, effect.out -> out.insert_return. `format` gives the desk loudspeakers around the listener, up to 7.1.4: then each channel is placed with its knobs of Space, `around` says how much of the returns goes to the sides, the back and the ceiling, and `monitor` chooses if without so many loudspeakers it is heard in two or, with headphones, around the head. With a wide format, the effects for the whole mix only take the version for two.",
    color: [58, 60, 66],
    params: PARAMS,
    inputs: &[
        audio("return1"),
        audio("return2"),
        audio("return3"),
        audio("return4"),
        audio("return5"),
        audio("return6"),
        audio("return7"),
        audio("return8"),
        audio("insert_return"),
    ],
    outputs: &[
        audio("send1"),
        audio("send2"),
        audio("send3"),
        audio("send4"),
        audio("send5"),
        audio("send6"),
        audio("send7"),
        audio("send8"),
        audio("insert_send"),
    ],
    track: Track::None,
    place: Place::Desk,
    // the song, and what each pair of loudspeakers plays
    buses: 1 + PAIRS,
    presets: &[],
    sampler: false,
    zones: 0,
    latency: |_| Limiter::LATE,
    plugin: None,
    build: |sr| Box::new(Output { returns: Default::default(), comp: Squash::default(), lately: 0.0, hears: Default::default(), gain: Ramp::default(), limiter: Limiter::default(), lowest: 1.0, release: [pole(0.06, sr), pole(0.6, sr)], wide: Wide::new(sr), alone: false }),
};

pub const FORMAT: usize = P::format as usize;
pub const VOLUME: usize = P::volume as usize;
pub const EARS: usize = P::monitor as usize;
const CEILING: f64 = 0.966;
/// Channels that can be placed, each with two sides.
const PLACED: usize = 256;

struct Output {
    returns: [Ramp; SENDS],
    comp: Squash,
    /// How much it has been taking away lately, and the filter of what it hears.
    lately: f64,
    hears: [BiquadState; 2],
    gain: Ramp,
    limiter: Limiter,
    /// Its gain in the last block.
    lowest: f64,
    release: [f64; 2],
    wide: Wide,
    /// Only the bed, as it goes to a file with objects: without what is one, and
    /// without the compressor nor the limiter.
    alone: bool,
}

/// What it needs with more than two loudspeakers.
struct Wide {
    /// For each side of each channel, the place that its gains are for, and them.
    last: Vec<([f64; 5], [f64; FEEDS])>,
    subs: Vec<Ramp>,
    /// The filter of the subwoofer.
    low: Biquad,
    states: [BiquadState; 2],
    /// The returns, late, for the sides, the back and the ceiling.
    echoes: [Delay; 2],
    peaks: Vec<TruePeak>,
    lines: Vec<Dry>,
    hold: Hold,
    ears: Binaural,
    said: [f64; FEEDS],
    fall: f64,
}

impl Wide {
    fn new(sr: f64) -> Wide {
        Wide {
            last: vec![([f64::NAN; 5], [0.0; FEEDS]); PLACED],
            subs: (0..PLACED / 2).map(|_| Ramp::default()).collect(),
            low: Biquad::lowpass(120.0, std::f64::consts::FRAC_1_SQRT_2, sr),
            states: Default::default(),
            echoes: std::array::from_fn(|_| Delay::new((0.05 * sr) as usize + BLOCK)),
            peaks: (0..FEEDS).map(|_| TruePeak::default()).collect(),
            lines: (0..PAIRS).map(|_| Dry::new(Limiter::LATE)).collect(),
            hold: Hold::default(),
            ears: Binaural::new(sr),
            said: [0.0; FEEDS],
            fall: (-(BLOCK as f64) / (0.25 * sr)).exp(),
        }
    }

    /// All the channels in their places.
    fn place(&mut self, format: usize, inputs: &Inputs, alone: bool, feeds: &mut [Signal]) {
        let mut sub = [0.0; BLOCK];
        for (c, (outs, p)) in inputs.channels().enumerate().take(PLACED / 2) {
            let spot = Spot::of(p);
            let source = outs[SOURCE];
            let send = if spot.lfe > -60.0 { db(spot.lfe) } else { 0.0 };
            for (i, gain) in self.subs[c].to(send, BLOCK).enumerate() {
                sub[i] += (source.l[i] + source.r[i]) * 0.5 * gain;
            }
            let object = alone && spot.object;
            for (side, (x, gain)) in surround::sides(spot.pan, spot.spread).into_iter().enumerate() {
                let (key, old) = &mut self.last[c * 2 + side];
                let now = [format as f64 + if object { 100.0 } else { 0.0 }, x, spot.y, spot.z, spot.size + gain * 10.0];
                let new = if now == *key { *old } else if object { [0.0; FEEDS] } else { surround::gains(format, [x, spot.y, spot.z], spot.size).map(|g| g * gain) };
                // the first time there is nowhere to come from
                let from = if key[0].is_nan() { new } else { *old };
                (*key, *old) = (now, new);
                let from_source = if side == 0 { &source.l } else { &source.r };
                for (feed, (a, b)) in from.into_iter().zip(new).enumerate() {
                    if a == 0.0 && b == 0.0 {
                        continue;
                    }
                    let to = if feed % 2 == 0 { &mut feeds[feed / 2].l } else { &mut feeds[feed / 2].r };
                    let step = (b - a) / BLOCK as f64;
                    for (i, (to, x)) in to.iter_mut().zip(from_source).enumerate() {
                        *to += x * (a + step * (i + 1) as f64);
                    }
                }
            }
        }
        let [a, b] = &mut self.states;
        for (to, x) in feeds[LFE / 2].r.iter_mut().zip(sub) {
            *to += self.low.tick(b, self.low.tick(a, x));
        }
    }

    /// The returns: in front as they are, and around a little later, so that the
    /// place of the sound does not move.
    fn surround(&mut self, format: usize, sr: f64, around: f64, back: &Signal, feeds: &mut [Signal]) {
        let has = |feed: usize| surround::speakers(format).iter().any(|s| s.feed == feed);
        for i in 0..BLOCK {
            feeds[0].l[i] += back.l[i];
            feeds[0].r[i] += back.r[i];
            self.echoes[0].push(back.l[i]);
            self.echoes[1].push(back.r[i]);
            for (pair, late, gain) in [(2, 0.011, 0.8), (3, 0.019, 0.7), (4, 0.014, 0.6), (5, 0.023, 0.6)] {
                if has(pair * 2) {
                    // the two behind and those over them, crossed
                    let [l, r] = if pair % 2 == 1 { [1, 0] } else { [0, 1] };
                    feeds[pair].l[i] += self.echoes[l].read(late * sr) * gain * around;
                    feeds[pair].r[i] += self.echoes[r].read(late * 1.07 * sr) * gain * around;
                }
            }
        }
    }
}

impl Processor for Output {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let (sends, rest) = out.split_at_mut(SENDS);
        let [insert, main, feeds @ ..] = rest else { return };
        for x in sends.iter_mut().chain([&mut *main]).chain(feeds.iter_mut()) {
            x.l.fill(0.0);
            x.r.fill(0.0);
        }
        let choice = |i: P| p[i as usize] as usize;
        let format = choice(P::format);
        let wide = format > 0;
        for (channel, _) in inputs.channels() {
            for (to, from) in [&mut *main].into_iter().chain(sends.iter_mut()).zip(channel).skip(wide as usize) {
                for i in 0..BLOCK {
                    to.l[i] += from.l[i];
                    to.r[i] += from.r[i];
                }
            }
        }
        for (n, ramp) in self.returns.iter_mut().enumerate() {
            let (l, r) = inputs.audio(n);
            for (i, gain) in ramp.to(db(p[P::return1 as usize + n]), BLOCK).enumerate() {
                main.l[i] += l[i] * gain;
                main.r[i] += r[i] * gain;
            }
        }
        if wide {
            // until here only the returns were in it
            self.wide.surround(format, cx.sr, p[P::around as usize], main, feeds);
            self.wide.place(format, inputs, self.alone, feeds);
        }
        let on = choice(P::comp_on) == 1 && !self.alone;
        let (attack, release) = (pole(ATTACKS[choice(P::comp_attack)], cx.sr), pole(RELEASES[choice(P::comp_release)], cx.sr));
        let (threshold, ratio, makeup) = (p[P::comp_threshold as usize], RATIOS[choice(P::comp_ratio)], db(p[P::comp_makeup as usize]));
        if !on {
            (self.comp.down, self.lately) = (0.0, 0.0);
        }
        self.lowest = 1.0;
        let mut glue = [1.0; BLOCK];
        let (cut, cutting, mix) = (Biquad::highpass(p[P::comp_cut as usize], 0.707, cx.sr), p[P::comp_cut as usize] > 20.5, p[P::comp_mix as usize]);
        let (auto, long) = (choice(P::comp_release) == 4, pole(1.5, cx.sr));
        if on {
            for (i, glue) in glue.iter_mut().enumerate() {
                let level = if cutting {
                    let sum = if wide { feeds.iter().enumerate().filter(|(n, _)| *n != LFE / 2).fold([0.0; 2], |s, (_, x)| [s[0] + x.l[i] * 0.7, s[1] + x.r[i] * 0.7]) } else { [main.l[i], main.r[i]] };
                    cut.tick(&mut self.hears[0], sum[0]).abs().max(cut.tick(&mut self.hears[1], sum[1]).abs())
                } else if wide {
                    // the subwoofer does not move the rest
                    feeds.iter().enumerate().fold(0f64, |m, (n, x)| m.max(x.l[i].abs()).max(if n == LFE / 2 { 0.0 } else { x.r[i].abs() }))
                } else {
                    main.l[i].abs().max(main.r[i].abs())
                };
                let mut want = (to_db(level) - threshold).max(0.0) * (1.0 - 1.0 / ratio);
                if auto {
                    self.lately += (self.comp.down - self.lately) * long;
                    want = want.max(self.lately.min(self.comp.down) * 0.9);
                }
                *glue = 1.0 + (self.comp.go(want, attack, release) * makeup - 1.0) * mix;
            }
            for x in feeds.iter_mut().filter(|_| wide).chain([&mut *main]) {
                for i in 0..BLOCK {
                    x.l[i] *= glue[i];
                    x.r[i] *= glue[i];
                }
            }
        }
        if wide {
            if p[EARS] > 0.5 { self.wide.ears.process(format, feeds, main) } else { surround::fold(feeds, main) }
        }
        (insert.l, insert.r) = (main.l, main.r);
        if let Some(back) = inputs.get(SENDS).filter(|_| !self.alone) {
            (main.l, main.r) = (back.l, back.r);
        }
        let [fast, slow] = self.release;
        for (i, gain) in self.gain.to(db(p[P::volume as usize]), BLOCK).enumerate() {
            [main.l[i], main.r[i]] = self.limiter.tick([main.l[i] * gain, main.r[i] * gain], CEILING, fast, slow);
            self.lowest = self.lowest.min(self.limiter.now_gain);
            if !wide {
                continue;
            }
            let w = &mut self.wide;
            let mut peak = 0f64;
            for (n, x) in feeds.iter_mut().enumerate() {
                (x.l[i], x.r[i]) = (x.l[i] * gain, x.r[i] * gain);
                peak = peak.max(w.peaks[n * 2].tick(x.l[i])).max(w.peaks[n * 2 + 1].tick(x.r[i]));
            }
            let down = w.hold.tick(peak, CEILING, fast, slow);
            for (x, line) in feeds.iter_mut().zip(&mut w.lines) {
                let y: Frame = line.tick(x.l[i], x.r[i]);
                [x.l[i], x.r[i]] = if self.alone { y } else { y.map(|y| (y * down).clamp(-CEILING, CEILING)) };
            }
            if !self.alone {
                self.lowest = self.lowest.min(down);
            }
        }
        for (n, said) in self.wide.said.iter_mut().enumerate() {
            let x = if n % 2 == 0 { &feeds[n / 2].l } else { &feeds[n / 2].r };
            *said = x.iter().fold(*said * self.wide.fall, |m, x| m.max(x.abs()));
        }
    }

    /// The level of each loudspeaker.
    fn tell(&self, said: &mut [f64; SAID]) {
        said[..FEEDS].copy_from_slice(&self.wide.said);
    }

    fn listen(&mut self, part: usize) {
        self.alone = part == 1;
    }

    fn reduction(&self) -> f64 {
        self.comp.down
    }

    fn limiting(&self) -> f64 {
        self.lowest
    }
}

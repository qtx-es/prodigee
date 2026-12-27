use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log};
use crate::dsp::{Limiter, Loudness, Quad, Ramp, Smooth, TruePeak, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

crate::params! {
    gain: lin("Gain", "Limiter", 0.0, 24.0, 0.0, "dB"),
    clip: lin("Clip", "Limiter", 0.0, 6.0, 0.0, "dB"),
    ceiling: lin("Ceiling", "Limiter", -24.0, 0.0, -1.0, "dB"),
    release: log("Release", "Limiter", 0.01, 1.0, 0.08, "s"),
}

pub static SPEC: Spec = Spec {
    kind: "limiter",
    title: "Limiter",
    about: "Makes something loud without going over its ceiling, also between samples (true peak): it sees each peak before it comes. Raise `gain` until it takes away 2 to 4 dB; `clip` lets the shortest peaks be rounded before, up to so many dB, which keeps the punch of the drums. For drums, a group, or anything that jumps out. The master already has one of its own for safety.",
    color: [92, 40, 72],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE + Limiter::LATE,
    plugin: None,
    build: |sr| Box::new(Loud { quad: Quad::default(), smooth: Default::default(), limiter: Limiter::default(), gain: Ramp::default(), down: 0.0, loudness: Loudness::new(sr), peaks: Default::default(), most: 0.0, playing: false }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Only safety", group: "Limiter", params: "gain=0 ceiling=-1 release=0.1" },
    Preset { name: "Louder drums", group: "Limiter", params: "gain=6 clip=3 ceiling=-3 release=0.05" },
    Preset { name: "Steady voice", group: "Limiter", params: "gain=5 ceiling=-6 release=0.2" },
];

struct Loud {
    quad: Quad,
    smooth: [Smooth; 2],
    limiter: Limiter,
    gain: Ramp,
    down: f64,
    /// Since the song started to play.
    loudness: Loudness,
    peaks: [TruePeak; 2],
    most: f64,
    playing: bool,
}

impl Processor for Loud {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let ceiling = 10f64.powf(g(P::ceiling) / 20.0);
        let (fast, slow) = (pole(g(P::release), cx.sr), pole(g(P::release) * 8.0, cx.sr));
        // over this, only so many dB get to the limiter
        let clip = g(P::clip);
        let room = ceiling * 10f64.powf((6.0 - clip) / 20.0);
        let (l, r) = inputs.audio(0);
        let mut fine = self.quad.up(l, r);
        let gains: [f64; BLOCK] = {
            let mut ramp = self.gain.to(db(g(P::gain)), BLOCK);
            std::array::from_fn(|_| ramp.next().unwrap_or(1.0))
        };
        for (x, smooth) in fine.iter_mut().zip(&mut self.smooth) {
            for (i, x) in x.iter_mut().enumerate() {
                *x *= gains[i / 4];
                if clip > 0.05 {
                    // straight up to 3/4, and then a curve that ends flat at 5/4
                    let z = *x / room;
                    let curve = |z: f64| {
                        let a = z.abs();
                        if a < 0.75 { z } else if a < 1.25 { (a - (a - 0.75).powi(2)).copysign(z) } else { z.signum() }
                    };
                    let integral = |z: f64| {
                        let a = z.abs();
                        let bend = |a: f64| 0.5 * a * a - (a - 0.75).powi(3) / 3.0;
                        if a < 0.75 { 0.5 * a * a } else if a < 1.25 { bend(a) } else { bend(1.25) + a - 1.25 }
                    };
                    *x = smooth.tick(z, curve, integral) * room;
                }
            }
        }
        let y = self.quad.down(&fine);
        let out = &mut out[0];
        let mut lowest = 1f64;
        if cx.playing && !self.playing {
            self.loudness.reset();
            self.most = 0.0;
        }
        self.playing = cx.playing;
        for i in 0..BLOCK {
            let [l, r] = self.limiter.tick([y[0][i], y[1][i]], ceiling, fast, slow);
            lowest = lowest.min(self.limiter.now_gain);
            self.loudness.tick([l, r], cx.sr);
            self.most = self.most.max(self.peaks[0].tick(l)).max(self.peaks[1].tick(r));
            (out.l[i], out.r[i]) = (l, r);
        }
        self.down = -to_db(lowest);
    }

    fn reduction(&self) -> f64 {
        self.down
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        let l = &self.loudness;
        said[..4].copy_from_slice(&[l.momentary, l.short, l.whole, to_db(self.most)]);
    }
}

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

const MOST: usize = 40;

crate::params! {
    bands: whole("Bands", "Vocoder", 4.0, MOST as f32, 20.0, ""),
    attack: log("Attack", "Vocoder", 0.0005, 0.5, 0.003, "s"),
    decay: log("Decay", "Vocoder", 0.005, 3.0, 0.04, "s"),
    shift: lin("Shift", "Vocoder", -1.0, 1.0, 0.0, "oct"),
    hold: choice("Hold", "Vocoder", &["off", "on"], 0),
    low: log("From", "Bands", 50.0, 500.0, 90.0, "Hz"),
    high: log("To", "Bands", 2000.0, 14000.0, 9000.0, "Hz"),
    sharp: lin("Sharp", "Bands", 0.5, 2.0, 1.0, "x"),
    tilt: lin("Tilt", "Bands", -12.0, 12.0, 0.0, "dB"),
    hiss: lin("Hiss", "Speech", 0.0, 1.0, 0.4, ""),
    through: lin("Consonants", "Speech", 0.0, 1.0, 0.2, ""),
    level: lin("Level", "Output", -24.0, 24.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "vocoder",
    title: "Vocoder",
    about: "Gives to the sound in `in` (a bright synth that lasts) the shape of the one in `modulator` (a voice, drums). `hiss` puts noise where the voice has an s and `through` lets its own highs pass, so that words are understood. `shift` moves the formants, and `hold` freezes the shape that there is. Few bands sound like a robot, many like the voice.",
    color: [78, 60, 92],
    params: PARAMS,
    inputs: &[audio("in"), audio("modulator"), cv("shift_cv")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Talking synth", group: "Vocoder", params: "" },
        Preset { name: "Old robot", group: "Vocoder", params: "bands=10 decay=0.08 hiss=0.2 through=0" },
        Preset { name: "Every word", group: "Vocoder", params: "bands=36 attack=0.001 decay=0.02 hiss=0.5 through=0.35" },
        Preset { name: "Drums into chords", group: "Vocoder", params: "bands=16 attack=0.0005 decay=0.12 hiss=0 through=0" },
        Preset { name: "Small person", group: "Vocoder", params: "shift=0.4 bands=28" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Vocoder { bands: [Band::default(); MOST], noise: Noise::new(17), s: Svf::default(), hush: [0.0; 2], highs: Default::default(), level: Ramp::default() }),
};

#[derive(Clone, Copy, Default)]
struct Band {
    hears: [Svf; 2],
    sings: [[Svf; 2]; 2],
    level: f64,
}

struct Vocoder {
    bands: [Band; MOST],
    noise: Noise,
    s: Svf,
    /// How much there is over and under 4 kHz.
    hush: [f64; 2],
    highs: [Svf; 2],
    level: Ramp,
}

impl Processor for Vocoder {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let n = g(P::bands) as usize;
        let (l, r) = inputs.audio(0);
        let (ml, mr) = inputs.audio(1);
        let ratio = (g(P::high) / g(P::low)).powf(1.0 / (n - 1) as f64);
        // each band ends where the next one starts
        let q = 1.0 / (ratio.sqrt() - 1.0 / ratio.sqrt()) * g(P::sharp);
        let shift = (g(P::shift) + inputs.cv(2)).exp2();
        let freq = |i: usize| g(P::low) * ratio.powi(i as i32);
        let top = cx.sr * 0.45;
        let hears: [SvfCoef; MOST] = std::array::from_fn(|i| SvfCoef::new(freq(i.min(n - 1)).min(top), q, cx.sr));
        let sings: [SvfCoef; MOST] = std::array::from_fn(|i| SvfCoef::new((freq(i.min(n - 1)) * shift).clamp(20.0, top), q, cx.sr));
        let tilt: [f64; MOST] = std::array::from_fn(|i| db(g(P::tilt) * (i as f64 / (n - 1) as f64 * 2.0 - 1.0)));
        let (attack, decay) = (pole(g(P::attack), cx.sr), pole(g(P::decay), cx.sr));
        let split = SvfCoef::new(4500.0, 0.7, cx.sr);
        let slow = pole(0.01, cx.sr);
        let hold = g(P::hold) > 0.5;
        let mix = g(P::mix);
        let up = 9.0 * g(P::sharp);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let m = (ml[i] + mr[i]) * 0.5;
            let (low, _, high) = self.s.tick(m, &split);
            self.hush[0] += (high.abs() - self.hush[0]) * slow;
            self.hush[1] += (low.abs() - self.hush[1]) * slow;
            // an s has more over 4 kHz than under it
            let s = (self.hush[0] / (self.hush[1] + 1e-4) - 0.4).clamp(0.0, 1.0) * g(P::hiss);
            let hiss = self.noise.tick() * s * 0.35;
            let x = [l[i] + hiss, r[i] + hiss];
            let mut y = [0.0; 2];
            for (b, band) in self.bands[..n].iter_mut().enumerate() {
                let one = band.hears[0].tick(m, &hears[b]).1 / q;
                let heard = band.hears[1].tick(one, &hears[b]).1.abs() / q;
                if !hold {
                    band.level += (heard - band.level) * if heard > band.level { attack } else { decay };
                }
                let k = band.level * tilt[b] * up;
                for s in 0..2 {
                    let one = band.sings[s][0].tick(x[s], &sings[b]).1 / q;
                    y[s] += band.sings[s][1].tick(one, &sings[b]).1 / q * k;
                }
            }
            let own = [ml[i], mr[i]];
            for s in 0..2 {
                y[s] = (y[s] * 0.8).tanh() * 1.25 + self.highs[s].tick(own[s], &split).2 * g(P::through);
                let dry = [l[i], r[i]][s];
                let o = dry * (1.0 - mix) + y[s] * mix * level;
                if s == 0 { out[0].l[i] = o } else { out[0].r[i] = o }
            }
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        for (said, band) in said.iter_mut().zip(&self.bands) {
            *said = band.level;
        }
    }
}

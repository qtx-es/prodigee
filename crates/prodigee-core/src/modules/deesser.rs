use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Dry, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

crate::params! {
    mode: choice("Mode", "De-esser", &["split", "wide"], 0),
    threshold: lin("Threshold", "De-esser", -30.0, 6.0, -16.0, "dB"),
    range: lin("Range", "De-esser", 0.0, 24.0, 8.0, "dB"),
    release: log("Release", "De-esser", 0.01, 0.4, 0.05, "s"),
    low: log("From", "Hears", 1500.0, 12000.0, 5000.0, "Hz"),
    high: log("To", "Hears", 4000.0, 20000.0, 13000.0, "Hz"),
}

const AHEAD: usize = 48;

pub static SPEC: Spec = Spec {
    kind: "deesser",
    title: "De-esser",
    about: "Takes away the esses of a voice, or the harshness of cymbals, only while they last. It compares what is between `low` and `high` with how loud the voice is, and not with a fixed level: so it does the same in a whisper and in a shout, and the threshold hardly has to be touched. `split` only turns down the highs, and `wide` all the sound. For a voice, 3 to 8 dB.",
    color: [108, 62, 88],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| AHEAD,
    plugin: None,
    build: |_| Box::new(DeEsser { line: Dry::new(AHEAD), hears: Default::default(), shelf: Default::default(), hiss: 0.0, voice: 0.0, held: 0.0, down: 0.0, over: 0.0, listening: false }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Voice", group: "De-esser", params: "threshold=-16 range=7" },
    Preset { name: "High voice", group: "De-esser", params: "low=6500 high=15000 threshold=-17 range=7" },
    Preset { name: "Strong", group: "De-esser", params: "low=4500 threshold=-21 range=13 release=0.07" },
    Preset { name: "Cymbals", group: "De-esser", params: "low=7000 high=18000 threshold=-14 range=5 release=0.12" },
];

struct DeEsser {
    line: Dry,
    hears: [[BiquadState; 2]; 2],
    shelf: [BiquadState; 2],
    /// Power of the esses, and of all the voice for a while.
    hiss: f64,
    voice: f64,
    held: f64,
    down: f64,
    over: f64,
    listening: bool,
}

impl Processor for DeEsser {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        const PART: usize = 8;
        let g = |i: P| p[i as usize];
        let split = g(P::mode) < 0.5;
        let hears = [Biquad::highpass(g(P::low), 0.9, cx.sr), Biquad::lowpass(g(P::high).max(g(P::low) * 1.2), 0.7, cx.sr)];
        let (quick, up, slow) = (pole(0.0012, cx.sr), pole(0.03, cx.sr), pole(1.2, cx.sr));
        let (attack, release) = (pole(0.0005, cx.sr), pole(g(P::release), cx.sr));
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        let mut shelf = Biquad::default();
        for i in 0..BLOCK {
            let x = [l[i], r[i]];
            let mut heard = [0.0; 2];
            for c in 0..2 {
                let y = hears[0].tick(&mut self.hears[c][0], x[c]);
                heard[c] = hears[1].tick(&mut self.hears[c][1], y);
            }
            let power = |x: [f64; 2]| (x[0] * x[0]).max(x[1] * x[1]);
            self.hiss += (power(heard) - self.hiss) * quick;
            let voice = power(x);
            self.voice += (voice - self.voice) * if voice > self.voice { up } else { slow };
            // of a power, half the decibels
            let (hiss, voice) = (to_db(self.hiss) * 0.5, to_db(self.voice) * 0.5);
            self.over = hiss - voice;
            let over = (self.over - g(P::threshold)).max(0.0);
            // almost silence is left alone
            let want = if voice < -58.0 { 0.0 } else { (over * 1.5).min(g(P::range)) };
            self.held = want.max(self.held - self.held * release);
            self.down += (self.held - self.down) * attack;
            if split && i % PART == 0 {
                shelf = if self.down > 0.05 { Biquad::shelf_q(-1.0, g(P::low) * 0.85, 0.8, -self.down, cx.sr) } else { Biquad::default() };
            }
            let late = self.line.tick(x[0], x[1]);
            let y: [f64; 2] = std::array::from_fn(|c| if split { shelf.tick(&mut self.shelf[c], late[c]) } else { late[c] * 10f64.powf(-self.down / 20.0) });
            [out.l[i], out.r[i]] = if self.listening { heard } else { y };
        }
    }

    fn reduction(&self) -> f64 {
        self.down
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[0] = self.over;
    }

    fn listen(&mut self, part: usize) {
        self.listening = part > 0;
    }
}

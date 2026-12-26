use crate::catalog::{Spec, audio, choice, cv, lin, log, notes};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, NoteEvent, Processor, Signal};

const WAVES: &[&str] = &["saw", "square", "triangle", "sine"];

crate::params! {
    osc1: choice("Osc 1", "Oscillators", WAVES, 0),
    osc2: choice("Osc 2", "Oscillators", WAVES, 0),
    semi: lin("Semi", "Oscillators", -24.0, 24.0, 0.0, "st"),
    detune: lin("Detune", "Oscillators", 0.0, 50.0, 8.0, "ct"),
    mix: lin("Mix", "Oscillators", 0.0, 1.0, 0.5, ""),
    noise: lin("Noise", "Oscillators", 0.0, 1.0, 0.0, ""),
    width: lin("Width", "Oscillators", 0.0, 1.0, 0.3, ""),
    filter: choice("Type", "Filter", &["lp24", "lp12", "bp", "hp"], 0),
    cutoff: log("Cutoff", "Filter", 30.0, 16000.0, 2000.0, "Hz"),
    reso: lin("Reso", "Filter", 0.0, 1.0, 0.2, ""),
    env: lin("Env", "Filter", -6.0, 6.0, 2.0, "oct"),
    vel: lin("Vel", "Filter", 0.0, 4.0, 0.5, "oct"),
    drive: lin("Drive", "Filter", 0.0, 24.0, 0.0, "dB"),
    f_attack: log("Attack", "Filter env", 0.001, 8.0, 0.002, "s"),
    f_decay: log("Decay", "Filter env", 0.01, 10.0, 0.4, "s"),
    f_sustain: lin("Sustain", "Filter env", 0.0, 1.0, 0.2, ""),
    f_release: log("Release", "Filter env", 0.01, 10.0, 0.3, "s"),
    a_attack: log("Attack", "Amp env", 0.001, 8.0, 0.003, "s"),
    a_decay: log("Decay", "Amp env", 0.01, 10.0, 0.5, "s"),
    a_sustain: lin("Sustain", "Amp env", 0.0, 1.0, 0.7, ""),
    a_release: log("Release", "Amp env", 0.01, 10.0, 0.25, "s"),
    mode: choice("Mode", "Voice", &["poly", "mono"], 0),
    glide: log("Glide", "Voice", 0.001, 1.0, 0.001, "s"),
    level: lin("Level", "Voice", -60.0, 6.0, -6.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "synth",
    title: "Analog Synth",
    about: "Subtractive synthesizer of 12 voices: two oscillators, noise, filter with its own envelope. `env` and `vel` open the filter by that many octaves with the envelope and with the velocity. In mono, notes that overlap (len longer than the distance to the next one) slide without restarting the envelopes, as in an acid bass; `glide` is how long the slide takes. CV: 1 moves the cutoff 4 octaves and the pitch 1 semitone.",
    color: [150, 62, 48],
    params: PARAMS,
    inputs: &[notes("notes"), cv("cutoff_cv"), cv("pitch_cv")],
    outputs: &[audio("out")],
    build: |_| {
        Box::new(Synth {
            voices: std::array::from_fn(|i| Voice { phase: [i as f32 * 0.137 % 1.0, i as f32 * 0.371 % 1.0], ..Default::default() }),
            held: Vec::with_capacity(32),
            clock: 0,
            noise: Noise::new(77),
            level: Ramp::default(),
        })
    },
};

#[derive(Default, Clone, Copy)]
struct Voice {
    pitch: f32,
    target: f32,
    vel: f32,
    gate: bool,
    age: u64,
    phase: [f32; 2],
    amp: Adsr,
    env: Adsr,
    /// Two in series for each side.
    filters: [[Svf; 2]; 2],
}

struct Synth {
    voices: [Voice; 12],
    /// In mono, the keys that are down, the last one at the end.
    held: Vec<(u8, f32)>,
    clock: u64,
    noise: Noise,
    level: Ramp,
}

impl Synth {
    fn note(&mut self, e: &NoteEvent, mono: bool) {
        self.clock += 1;
        let (pitch, clock) = (e.pitch as f32, self.clock);
        let start = |v: &mut Voice| {
            v.vel = e.vel;
            v.gate = true;
            v.age = clock;
            v.amp.trigger();
            v.env.trigger();
        };
        if mono {
            let v = &mut self.voices[0];
            self.held.retain(|h| h.0 != e.pitch);
            if e.vel > 0.0 {
                let slide = v.gate && !self.held.is_empty();
                if self.held.len() < self.held.capacity() {
                    self.held.push((e.pitch, e.vel));
                }
                v.target = pitch;
                if !slide {
                    v.pitch = pitch;
                    start(v);
                }
            } else if let Some(&(last, _)) = self.held.last() {
                v.target = last as f32;
            } else {
                v.gate = false;
            }
        } else if e.vel > 0.0 {
            // a free one; if there is none, the oldest, better if it is ending
            let last = self.voices.iter().max_by_key(|v| v.age).map_or(pitch, |v| if v.age == 0 { pitch } else { v.target });
            let v = self.voices.iter_mut().min_by_key(|v| (v.gate, v.amp.level > 0.001, v.age)).expect("there are 12");
            v.target = pitch;
            v.pitch = last;
            start(v);
        } else {
            for v in self.voices.iter_mut().filter(|v| v.gate && v.target == pitch) {
                v.gate = false;
            }
        }
    }
}

impl Processor for Synth {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let out = &mut out[0];
        out.l.fill(0.0);
        out.r.fill(0.0);
        let mono = g(P::mode) > 0.5;
        if inputs.get(0).is_none() {
            self.release();
        }
        let events = inputs.get(0).map_or(&[][..], |s| &s.notes);
        let amp = AdsrCoef::new(g(P::a_attack), g(P::a_decay), g(P::a_sustain), g(P::a_release), cx.sr);
        let env = AdsrCoef::new(g(P::f_attack), g(P::f_decay), g(P::f_sustain), g(P::f_release), cx.sr);
        let shapes = [g(P::osc1) as usize, g(P::osc2) as usize];
        let offsets = [inputs.cv(2) - g(P::detune) / 200.0, inputs.cv(2) + g(P::semi).round() + g(P::detune) / 200.0];
        let mix = g(P::mix);
        let gains = [(1.0 - mix).min(0.5) * 2.0, mix.min(0.5) * 2.0];
        let side = g(P::width) * 0.5;
        let drive = db(g(P::drive));
        let q = 0.6 * 30f32.powf(g(P::reso));
        let filter = g(P::filter) as usize;
        const PART: usize = 16;
        let glide = if g(P::glide) <= 0.0011 { 1.0 } else { pole(g(P::glide) / 3.0, cx.sr / PART as f32) };
        let mut next = 0;

        for from in (0..BLOCK).step_by(PART) {
            // the notes are placed with a precision of 16 samples, a third of a millisecond
            while next < events.len() && events[next].at < from + PART {
                self.note(&events[next], mono);
                next += 1;
            }
            for v in &mut self.voices {
                if !v.gate && v.amp.level < 1e-4 {
                    continue;
                }
                v.pitch += (v.target - v.pitch) * glide;
                let dt = offsets.map(|o| (440.0 * 2f32.powf((v.pitch + o - 69.0) / 12.0) / cx.sr).min(0.45));
                let octaves = v.env.level * g(P::env) + v.vel * g(P::vel) + inputs.cv(1) * 4.0;
                // from here up it is only harmonics that nobody hears
                let cutoff = (g(P::cutoff) * 2f32.powf(octaves)).clamp(20.0, 18000.0);
                let coef = SvfCoef::new(cutoff, q, cx.sr);
                let flat = SvfCoef::new(cutoff, 0.6, cx.sr);
                let loud = 0.35 * (0.3 + 0.7 * v.vel);
                for i in from..from + PART {
                    let mut x = [0.0; 2];
                    for (o, x) in x.iter_mut().enumerate() {
                        *x = wave(shapes[o], v.phase[o], dt[o]) * gains[o];
                        v.phase[o] = (v.phase[o] + dt[o]).fract();
                    }
                    let noise = self.noise.tick() * g(P::noise);
                    let a = v.amp.tick(v.gate, &amp) * loud;
                    v.env.tick(v.gate, &env);
                    let sides = [x[0] * (0.5 + side) + x[1] * (0.5 - side), x[0] * (0.5 - side) + x[1] * (0.5 + side)];
                    for (c, x) in sides.into_iter().enumerate() {
                        let x = x + noise;
                        let x = if drive > 1.001 { (x * drive).tanh() } else { x };
                        let [first, second] = &mut v.filters[c];
                        let y = match filter {
                            0 => second.tick(first.tick(x, &flat).0, &coef).0,
                            1 => first.tick(x, &coef).0,
                            2 => first.tick(x, &coef).1 / q.max(1.0),
                            _ => first.tick(x, &coef).2,
                        };
                        // the peak of the resonance saturates instead of hurting
                        let y = (y * 0.5).tanh() * 2.0 * a;
                        if c == 0 { out.l[i] += y } else { out.r[i] += y }
                    }
                }
            }
        }
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            out.l[i] *= level;
            out.r[i] *= level;
        }
    }

    fn release(&mut self) {
        self.held.clear();
        self.voices.iter_mut().for_each(|v| v.gate = false);
    }
}

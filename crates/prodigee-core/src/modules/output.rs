use crate::catalog::{Place, Spec, Track, audio, choice, lin};
use crate::dsp::{Ramp, Squash, db, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use crate::modules::channel::SENDS;

const ATTACKS: [f32; 6] = [0.0001, 0.0003, 0.001, 0.003, 0.01, 0.03];
const RELEASES: [f32; 4] = [0.1, 0.3, 0.6, 1.2];
const RATIOS: [f32; 3] = [2.0, 4.0, 10.0];

crate::params! {
    comp_on: choice("On", "Bus compressor", &["off", "on"], 0),
    comp_ratio: choice("Ratio", "Bus compressor", &["2:1", "4:1", "10:1"], 0),
    comp_attack: choice("Attack", "Bus compressor", &["0.1 ms", "0.3 ms", "1 ms", "3 ms", "10 ms", "30 ms"], 4),
    comp_release: choice("Release", "Bus compressor", &["0.1 s", "0.3 s", "0.6 s", "1.2 s"], 0),
    comp_threshold: lin("Thresh", "Bus compressor", -40.0, 0.0, -12.0, "dB"),
    comp_makeup: lin("Makeup", "Bus compressor", 0.0, 15.0, 0.0, "dB"),
    return1: lin("1", "Returns", -60.0, 6.0, 0.0, "dB"),
    return2: lin("2", "Returns", -60.0, 6.0, 0.0, "dB"),
    return3: lin("3", "Returns", -60.0, 6.0, 0.0, "dB"),
    return4: lin("4", "Returns", -60.0, 6.0, 0.0, "dB"),
    return5: lin("5", "Returns", -60.0, 6.0, 0.0, "dB"),
    return6: lin("6", "Returns", -60.0, 6.0, 0.0, "dB"),
    return7: lin("7", "Returns", -60.0, 6.0, 0.0, "dB"),
    return8: lin("8", "Returns", -60.0, 6.0, 0.0, "dB"),
    volume: lin("Master", "Master", -60.0, 6.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "output",
    title: "Master Section",
    about: "The master of the desk, always there with the id `out`. It adds all the channels by itself, plus the returns of the effects, and passes them through the bus compressor, which glues the mix, the master fader and a safety limiter at -0.3 dBFS. A shared effect: out.send1 -> effect.in, effect.out -> out.return1, with the effect at mix 1, and then `send1` of each channel.",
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
    ],
    track: Track::None,
    place: Place::Desk,
    // the song
    buses: 1,
    presets: &[],
    sampler: false,
    build: |sr| Box::new(Output { returns: Default::default(), comp: Squash::default(), gain: Ramp::default(), hold: 1.0, release: pole(0.12, sr) }),
};

struct Output {
    returns: [Ramp; SENDS],
    comp: Squash,
    gain: Ramp,
    hold: f32,
    release: f32,
}

impl Processor for Output {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        const CEILING: f32 = 0.966;
        let (sends, main) = out.split_at_mut(SENDS);
        let main = &mut main[0];
        for x in sends.iter_mut().chain([&mut *main]) {
            x.l.fill(0.0);
            x.r.fill(0.0);
        }
        for channel in inputs.channels() {
            for (to, from) in [&mut *main].into_iter().chain(sends.iter_mut()).zip(channel) {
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
        let choice = |i: P| p[i as usize] as usize;
        let on = choice(P::comp_on) == 1;
        let (attack, release) = (pole(ATTACKS[choice(P::comp_attack)], cx.sr), pole(RELEASES[choice(P::comp_release)], cx.sr));
        let (threshold, ratio, makeup) = (p[P::comp_threshold as usize], RATIOS[choice(P::comp_ratio)], db(p[P::comp_makeup as usize]));
        if !on {
            self.comp.down = 0.0;
        }
        for (i, gain) in self.gain.to(db(p[P::volume as usize]), BLOCK).enumerate() {
            let level = main.l[i].abs().max(main.r[i].abs());
            let glue = if on { self.comp.tick(level, threshold, ratio, attack, release) * makeup } else { 1.0 };
            let (l, r) = (main.l[i] * glue * gain, main.r[i] * glue * gain);
            self.hold += (1.0 - self.hold) * self.release;
            self.hold = self.hold.min(CEILING / l.abs().max(r.abs()).max(CEILING));
            main.l[i] = l * self.hold;
            main.r[i] = r * self.hold;
        }
    }

    fn reduction(&self) -> f32 {
        self.comp.down
    }

    fn limiting(&self) -> f32 {
        self.hold
    }
}

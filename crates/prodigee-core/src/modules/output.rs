use crate::catalog::{Place, Spec, Track, audio, choice, lin};
use crate::dsp::{Limiter, Ramp, Squash, db, pole};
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
    about: "The master of the desk, always there with the id `out`. It adds all the channels by itself, plus the returns of the effects, and passes them through the bus compressor, which glues the mix, the master fader and a safety limiter at -0.3 dB of true peak. A shared effect: out.send1 -> effect.in, effect.out -> out.return1, with the effect at mix 1, and then `send1` of each channel. Effects for the whole mix go after the bus compressor: out.insert_send -> effect.in, effect.out -> out.insert_return.",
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
    // the song
    buses: 1,
    presets: &[],
    sampler: false,
    latency: |_| Limiter::LATE,
    build: |sr| Box::new(Output { returns: Default::default(), comp: Squash::default(), gain: Ramp::default(), limiter: Limiter::default(), lowest: 1.0, release: [pole(0.06, sr), pole(0.6, sr)] }),
};

struct Output {
    returns: [Ramp; SENDS],
    comp: Squash,
    gain: Ramp,
    limiter: Limiter,
    /// Its gain in the last block.
    lowest: f32,
    release: [f32; 2],
}

impl Processor for Output {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        const CEILING: f32 = 0.966;
        let (sends, rest) = out.split_at_mut(SENDS);
        let [insert, main] = rest else { return };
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
        self.lowest = 1.0;
        for i in 0..BLOCK {
            let level = main.l[i].abs().max(main.r[i].abs());
            let glue = if on { self.comp.tick(level, threshold, ratio, attack, release) * makeup } else { 1.0 };
            main.l[i] *= glue;
            main.r[i] *= glue;
        }
        (insert.l, insert.r) = (main.l, main.r);
        if let Some(back) = inputs.get(SENDS) {
            (main.l, main.r) = (back.l, back.r);
        }
        for (i, gain) in self.gain.to(db(p[P::volume as usize]), BLOCK).enumerate() {
            let (l, r) = (main.l[i] * gain, main.r[i] * gain);
            [main.l[i], main.r[i]] = self.limiter.tick([l, r], CEILING, self.release[0], self.release[1]);
            self.lowest = self.lowest.min(self.limiter.now_gain);
        }
    }

    fn reduction(&self) -> f32 {
        self.comp.down
    }

    fn limiting(&self) -> f32 {
        self.lowest
    }
}

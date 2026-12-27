use crate::catalog::{Place, Track, Param, Spec, audio, choice, lin};
use crate::dsp::{Ramp, db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const CHANNELS: usize = 8;
const PER_CHANNEL: usize = 4;

macro_rules! channels {
    ($($n:literal)*) => {
        &[$(
            lin("Level", concat!("Ch ", $n), -60.0, 6.0, -6.0, "dB").key(concat!("level", $n)),
            lin("Pan", concat!("Ch ", $n), -1.0, 1.0, 0.0, "").key(concat!("pan", $n)),
            lin("Send", concat!("Ch ", $n), -60.0, 6.0, -60.0, "dB").key(concat!("send", $n)),
            choice("Mute", concat!("Ch ", $n), &["off", "on"], 0).key(concat!("mute", $n)),
        )*]
    };
}

static PARAMS: &[Param] = channels!(1 2 3 4 5 6 7 8);

pub static SPEC: Spec = Spec {
    kind: "mixer",
    title: "Line Mixer 8",
    about: "Small mixer to join several sounds before a single channel of the desk, for example layers or a group with its own effects. The song is mixed in the desk, with `channel`, not here. -60 dB is silence.",
    color: [74, 84, 98],
    params: PARAMS,
    inputs: &[audio("in1"), audio("in2"), audio("in3"), audio("in4"), audio("in5"), audio("in6"), audio("in7"), audio("in8"), audio("return")],
    outputs: &[audio("out"), audio("send")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Mixer::default()),
};

#[derive(Default)]
struct Mixer {
    /// Left, right and send of each channel.
    gains: [[Ramp; 3]; CHANNELS],
}

impl Processor for Mixer {
    fn process(&mut self, _: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let [main, send] = out else { return };
        let back = inputs.audio(CHANNELS);
        main.l = *back.0;
        main.r = *back.1;
        send.l.fill(0.0);
        send.r.fill(0.0);
        for (c, ramps) in self.gains.iter_mut().enumerate() {
            let [level, pan, amount, mute] = p[c * PER_CHANNEL..][..PER_CHANNEL] else { continue };
            let level = if mute > 0.5 { 0.0 } else { db(level) };
            let (l, r) = inputs.audio(c);
            let left = ramps[0].to(level * (1.0 - pan).min(1.0), BLOCK);
            let right = ramps[1].to(level * (1.0 + pan).min(1.0), BLOCK);
            let sent = ramps[2].to(db(amount), BLOCK);
            for (i, ((left, right), sent)) in left.zip(right).zip(sent).enumerate() {
                let (l, r) = (l[i] * left, r[i] * right);
                main.l[i] += l;
                main.r[i] += r;
                send.l[i] += l * sent;
                send.r[i] += r * sent;
            }
        }
    }
}

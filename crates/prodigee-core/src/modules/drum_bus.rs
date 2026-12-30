use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log};
use crate::dsp::{Biquad, BiquadState, Dry, Quad, Ramp, Still, bend, db, db_gain, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    punch: lin("Punch", "Hits", -1.0, 1.0, 0.3, ""),
    tail: lin("Tail", "Hits", -1.0, 1.0, 0.0, ""),
    squash: lin("Squash", "Hits", 0.0, 1.0, 0.25, ""),
    body: lin("Body", "Tone", -12.0, 12.0, 2.0, "dB"),
    body_freq: log("Body at", "Tone", 40.0, 250.0, 75.0, "Hz"),
    box_: lin("Box", "Tone", -12.0, 6.0, -1.5, "dB"),
    snap: lin("Snap", "Tone", -12.0, 12.0, 1.5, "dB"),
    dirt: lin("Dirt", "Dirt", 0.0, 1.0, 0.2, ""),
    clip: lin("Clip", "Dirt", 0.0, 12.0, 2.0, "dB"),
    width: lin("Width", "Output", 0.0, 2.0, 1.0, ""),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "drum_bus",
    title: "Fruit Punch",
    about: "Everything that the group of the drums needs, in the order that it needs it: `punch` and `tail` shape the hits whatever their level is, `squash` adds under them the same drums very compressed, `body` lifts the kick at its note, `box_` takes away the cardboard of 400 Hz, `snap` is the stick, `dirt` a valve and a transistor, and `clip` cuts the peaks by so many dB without a limiter that pumps; the lows stay in the center when `width` opens the rest. Put it in the channel where all the drums go. It also makes a loop, or a single kick, hit harder.",
    color: [140, 60, 70],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |_| Box::new(DrumBus { quad: Quad::default(), dry: Dry::new(Quad::LATE), sides: Default::default(), hit: Default::default(), press: 0.0, side_low: Default::default(), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Harder", group: "Drums", params: "punch=0.5 squash=0.3 body=3 snap=2 level=-2" },
    Preset { name: "Dry and near", group: "Drums", params: "punch=0.3 tail=-0.6 squash=0.1 body=2 box_=-3 clip=3 level=-1" },
    Preset { name: "The room comes up", group: "Drums", params: "punch=0.1 tail=0.4 squash=0.7 dirt=0.3 level=-4" },
    Preset { name: "Boom", group: "Drums", params: "punch=0.3 body=6 body_freq=55 box_=-4 dirt=0.35 clip=4 level=-4" },
    Preset { name: "Broken", group: "Drums", params: "punch=0.4 squash=0.8 snap=4 dirt=0.9 clip=8 level=-7" },
    Preset { name: "Only the peaks", group: "Drums", params: "punch=0 squash=0 body=0 box_=0 snap=0 dirt=0 clip=5" },
];

#[derive(Default)]
struct Side {
    tone: [BiquadState; 3],
    still: Still,
}

struct DrumBus {
    quad: Quad,
    dry: Dry,
    sides: [Side; 2],
    /// The wave without its holes, and those that follow it at their own pace.
    hit: [f64; 6],
    /// What the compressor of `squash` takes away.
    press: f64,
    side_low: BiquadState,
    level: Ramp,
}

impl Processor for DrumBus {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let [fall, quick, slow, short, long, soft] = [0.012, 0.0008, 0.018, 0.045, 0.45, 0.0005].map(|t| pole(t, sr));
        let (press_in, press_out) = (pole(0.0012, sr), pole(0.11, sr));
        let tone = [Biquad::peak(g(P::body_freq), 0.9, g(P::body), sr), Biquad::peak(400.0, 0.8, g(P::box_), sr), Biquad::shelf_q(-1.0, 4200.0, 0.6, g(P::snap), sr)];
        let (punch, tail, squash, dirt, width) = (g(P::punch), g(P::tail), g(P::squash), g(P::dirt), g(P::width));
        let deep = Biquad::highpass(160.0, 0.6, sr);
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        for i in 0..BLOCK {
            let [peak, fast, lazy, slack, brief, gain] = &mut self.hit;
            let both = l[i].abs().max(r[i].abs());
            *peak = both.max(*peak - *peak * fall);
            let at = to_db(*peak).max(-80.0);
            *fast += (at - *fast) * if at > *fast { quick } else { fall };
            *lazy += (at - *lazy) * if at > *lazy { slow } else { fall };
            *slack += (at - *slack) * if at > *slack { quick } else { long };
            *brief += (at - *brief) * if at > *brief { quick } else { short };
            let quiet = ((at + 80.0) / 20.0).min(1.0);
            let want = ((*fast - *lazy).clamp(0.0, 15.0) * punch * 0.7 + (*slack - *brief).clamp(0.0, 24.0) * tail).clamp(-30.0, 15.0) * quiet;
            *gain += (want - *gain) * soft;
            let shape = db_gain(*gain);
            // the compressed copy, that only counts in what is soft
            let over = ((at + 34.0).max(0.0) * 0.88).min(30.0);
            self.press += (over - self.press) * if over > self.press { press_in } else { press_out };
            let under = db_gain(17.0 - self.press) * squash * 0.8;
            for (x, side) in x.iter_mut().zip(&mut self.sides) {
                let mut y = x[i] * (shape + under);
                for (f, state) in tone.iter().zip(&mut side.tone) {
                    y = f.tick(state, y);
                }
                x[i] = y;
            }
            let (mid, wide) = ((x[0][i] + x[1][i]) * 0.5, (x[0][i] - x[1][i]) * 0.5);
            let open = if width > 1.0 { wide + deep.tick(&mut self.side_low, wide) * (width - 1.0) } else { wide * width };
            (x[0][i], x[1][i]) = (mid + open, mid - open);
        }
        let mut fine = self.quad.up(&x[0], &x[1]);
        let drive = db_gain(dirt * 20.0);
        let back = drive.powf(-0.7);
        let ceiling = db_gain(-g(P::clip));
        for (x, side) in fine.iter_mut().zip(&mut self.sides) {
            for x in x.iter_mut() {
                let bent = bend(*x * drive, 0.3) * back;
                let y = *x + (bent - *x) * (dirt * 3.0).min(1.0);
                let y = side.still.tick(y, 0.9999);
                // straight until near its ceiling, and round from there
                let (a, knee) = (y.abs(), ceiling * 0.8);
                *x = if a > knee { (knee + (ceiling - knee) * ((a - knee) / (ceiling - knee)).tanh()) * y.signum() } else { y };
            }
        }
        let y = self.quad.down(&fine);
        let mix = g(P::mix);
        let out = &mut out[0];
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = self.dry.tick(l[i], r[i]);
            let [a, b] = [0, 1].map(|c| x[c] + (y[c][i] * level - x[c]) * mix);
            (out.l[i], out.r[i]) = (a, b);
        }
    }
}

use crate::catalog::{Place, Spec, Track, audio, choice};
use crate::engine::{Context, Inputs, Processor, Signal, Sound};

crate::params! {
    input: choice("Input", "Recording", &["stereo", "left", "right"], 0),
    rec: choice("Rec", "Recording", &["off", "on"], 0),
    monitor: choice("Monitor", "Recording", &["off", "on"], 0),
}

pub static SPEC: Spec = Spec {
    kind: "audio",
    title: "Audio Track",
    about: "Plays the takes that the person recorded or imported, placed as clips in its track. With `rec` on it records when the person presses record; `monitor` lets the input through. It records what comes from the sound card, or, if something is connected to its `in`, that: the `out` of a channel, of an instrument or of an effect, or out.insert_send for the whole mix, while they play. It is only recorded, not heard again. Clips of sound do not stretch when the tempo changes; they can have fades.",
    color: [62, 92, 128],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::Audio,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(AudioTrack),
};

struct AudioTrack;

/// Which sides of the input a track takes.
pub fn choose<T: Copy>(input: f64, l: T, r: T) -> (T, T) {
    match input as usize {
        0 => (l, r),
        1 => (l, l),
        _ => (r, r),
    }
}

impl Processor for AudioTrack {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        // so that a cut does not click
        const FADE: f64 = 0.003;
        let out = &mut out[0];
        out.l.fill(0.0);
        out.r.fill(0.0);
        for span in cx.spans {
            for clip in cx.clips.iter().filter(|c| c.start < span.to && c.start + c.len > span.from) {
                let Sound::Audio { take: Some(take), offset, gain, fades } = &clip.sound else { continue };
                let moves = cx.time.moves();
                // each turn starts again: from where, and how long until the end
                let turn = clip.cycle.map_or(0.0, |c| ((span.from - clip.start).max(0.0) / c).floor() * c);
                let since = |step: f64| if moves { cx.time.seconds(step) } else { step * cx.step_seconds };
                // slightly faster or slower if it follows another machine
                let pace = if moves { 1.0 / cx.sr } else { cx.per_sample * cx.step_seconds };
                let (start, end) = (since(clip.start), since(clip.start + clip.len));
                let (mut from, now) = (since(clip.start + turn), since(span.from));
                let mut next = clip.cycle.map_or(f64::INFINITY, |c| clip.start + turn + c);
                for i in 0..span.n {
                    let step = span.from + i as f64 * cx.per_sample;
                    if step < clip.start || step >= clip.start + clip.len {
                        continue;
                    }
                    if step >= next {
                        from = since(next);
                        next += clip.cycle.unwrap_or(f64::INFINITY);
                    }
                    let time = now + i as f64 * pace;
                    let (into, left) = ((time - start).max(0.0), (end - time).max(0.0));
                    // two that cross each other are always as loud
                    let fade = |t: f64, long: f64| if long > FADE { ((t / long).min(1.0) * std::f64::consts::FRAC_PI_2).sin() } else { (t / FADE).min(1.0) };
                    let k = gain * fade(into, fades.0) * fade(left, fades.1);
                    let (l, r) = take.at(offset + time - from);
                    out.l[span.at + i] += l * k;
                    out.r[span.at + i] += r * k;
                }
            }
        }
        // what comes by the cable is already in the desk
        if p[P::monitor as usize] > 0.5 && inputs.get(0).is_none() {
            for (i, (l, r)) in cx.input.0.iter().zip(cx.input.1).enumerate() {
                let (l, r) = choose(p[P::input as usize], *l, *r);
                out.l[i] += l;
                out.r[i] += r;
            }
        }
    }
}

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
    about: "Plays the takes that the person recorded or imported, placed as clips in its track. With `rec` on it records when the person presses record; `monitor` lets the input through. Clips of sound do not stretch when the tempo changes.",
    color: [62, 92, 128],
    params: PARAMS,
    inputs: &[],
    outputs: &[audio("out")],
    track: Track::Audio,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    latency: |_| 0,
    build: |_| Box::new(AudioTrack),
};

struct AudioTrack;

/// Which sides of the input a track takes.
pub fn choose(input: f32, l: f32, r: f32) -> (f32, f32) {
    match input as usize {
        0 => (l, r),
        1 => (l, l),
        _ => (r, r),
    }
}

impl Processor for AudioTrack {
    fn process(&mut self, cx: &Context, p: &[f32], _: &Inputs, out: &mut [Signal]) {
        // so that a cut does not click
        const FADE: f64 = 0.003;
        let out = &mut out[0];
        out.l.fill(0.0);
        out.r.fill(0.0);
        for span in cx.spans {
            for clip in cx.clips.iter().filter(|c| c.start < span.to && c.start + c.len > span.from) {
                let Sound::Audio { take: Some(take), offset, gain } = &clip.sound else { continue };
                for i in 0..span.n {
                    let time = span.from + i as f64 * cx.per_sample - clip.start;
                    if time < 0.0 || time >= clip.len {
                        continue;
                    }
                    let edge = (time.min(clip.len - time) * cx.step_seconds as f64 / FADE).min(1.0) as f32;
                    let inside = clip.cycle.map_or(time, |c| time % c);
                    let (l, r) = take.at(offset + inside * cx.step_seconds as f64);
                    out.l[span.at + i] += l * gain * edge;
                    out.r[span.at + i] += r * gain * edge;
                }
            }
        }
        if p[P::monitor as usize] > 0.5 {
            for (i, (l, r)) in cx.input.0.iter().zip(cx.input.1).enumerate() {
                let (l, r) = choose(p[P::input as usize], *l, *r);
                out.l[i] += l;
                out.r[i] += r;
            }
        }
    }
}

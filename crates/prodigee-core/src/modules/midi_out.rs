use crate::catalog::{Place, Spec, Track, choice, lin, notes, whole};
use crate::engine::{Context, Processor, Sent};

const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    channel: whole("Channel", "MIDI", 1.0, 16.0, 1.0, ""),
    program: whole("Program", "MIDI", 0.0, 128.0, 0.0, ""),
    transpose: whole("Transpose", "MIDI", -24.0, 24.0, 0.0, "st"),
    clock: choice("Clock", "MIDI", SWITCH, 0),
    cc1: lin("Value", "Control A", 0.0, 127.0, 0.0, ""),
    cc1_n: whole("Number", "Control A", 0.0, 119.0, 74.0, ""),
    cc2: lin("Value", "Control B", 0.0, 127.0, 0.0, ""),
    cc2_n: whole("Number", "Control B", 0.0, 119.0, 71.0, ""),
    cc3: lin("Value", "Control C", 0.0, 127.0, 0.0, ""),
    cc3_n: whole("Number", "Control C", 0.0, 119.0, 1.0, ""),
    cc4: lin("Value", "Control D", 0.0, 127.0, 100.0, ""),
    cc4_n: whole("Number", "Control D", 0.0, 119.0, 7.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "midi_out",
    title: "MIDI Out",
    about: "Plays a synthesizer outside of the computer: the notes of its track, and four controls that can be automated, go out by the MIDI output that is chosen in the Audio menu, in the channel `channel`. `program` changes its sound, 0 leaves it. With `clock` on it also sends start, stop and the clock, so that others follow the tempo. Its sound comes back in an audio track.",
    color: [70, 74, 70],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(MidiOut { playing: false, program: 0, controls: [None; 4], down: [None; 128] }),
};

struct MidiOut {
    playing: bool,
    program: u8,
    /// The last number and value of each control.
    controls: [Option<(u8, u8)>; 4],
    /// The channel and the pitch that each key started: they can change before
    /// it ends.
    down: [Option<(u8, u8)>; 128],
}

impl Processor for MidiOut {
    fn send(&mut self, cx: &Context, p: &[f64], out: &mut dyn FnMut(usize, Sent)) {
        let g = |i: P| p[i as usize];
        let channel = g(P::channel) as u8 - 1;
        if g(P::clock) > 0.5 {
            if cx.playing != self.playing {
                // from the start, or from where it is
                let place = (cx.from as u32).min(16383);
                if cx.playing && place > 0 {
                    out(0, [0xf2, (place & 127) as u8, (place >> 7) as u8]);
                }
                out(0, [if !cx.playing { 0xfc } else if place == 0 { 0xfa } else { 0xfb }, 0, 0]);
            }
            for span in cx.spans {
                // 24 for each quarter note, which are four steps
                // one block ends exactly where the next starts
                let mut tick = (span.from * 6.0).ceil();
                while tick < span.to * 6.0 {
                    out(span.at + (((tick / 6.0 - span.from) / cx.per_sample).max(0.0) as usize).min(span.n - 1), [0xf8, 0, 0]);
                    tick += 1.0;
                }
            }
        }
        self.playing = cx.playing;
        let program = g(P::program) as u8;
        if program != self.program {
            self.program = program;
            if program > 0 {
                out(0, [0xc0 | channel, program - 1, 0]);
            }
        }
        for (i, was) in self.controls.iter_mut().enumerate() {
            let now = (p[P::cc1_n as usize + 2 * i] as u8, p[P::cc1 as usize + 2 * i].round() as u8);
            // until it moves, the synthesizer has its own
            if was.replace(now).is_some_and(|w| w != now) {
                out(0, [0xb0 | channel, now.0, now.1]);
            }
        }
        for e in cx.notes {
            let key = &mut self.down[e.pitch as usize & 127];
            if let Some((channel, pitch)) = key.take() {
                out(e.at, [0x80 | channel, pitch, 0]);
            }
            let pitch = e.pitch as i32 + g(P::transpose) as i32;
            if e.vel > 0.0 && (0..128).contains(&pitch) {
                *key = Some((channel, pitch as u8));
                out(e.at, [0x90 | channel, pitch as u8, (e.vel * 127.0).round().clamp(1.0, 127.0) as u8]);
            }
        }
    }
}

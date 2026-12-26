use crate::catalog::{Spec, choice, lin, notes};
use crate::engine::{BLOCK, Context, Inputs, NoteEvent, Processor, Signal};

crate::params! {
    pattern: choice("Pattern", "Pattern", &["A", "B", "C", "D"], 0),
    swing: lin("Swing", "Pattern", 0.0, 1.0, 0.0, ""),
    transpose: lin("Transpose", "Pattern", -24.0, 24.0, 0.0, "st"),
    gate: lin("Gate", "Pattern", 0.1, 1.5, 1.0, "x"),
}

pub static SPEC: Spec = Spec {
    kind: "sequencer",
    title: "Sequencer",
    about: "Plays its pattern in a loop. It has four slots (0 to 3 in the `pattern` operation, A to D in the parameter) and plays the one chosen by `pattern`. A step is a sixteenth note; 16 steps are a 4/4 bar. One sequencer per instrument.",
    color: [46, 72, 66],
    params: PARAMS,
    inputs: &[],
    outputs: &[notes("notes")],
    build: |_| Box::new(Sequencer { held: Vec::with_capacity(64), preview: None }),
};

struct Held {
    pitch: u8,
    /// In steps of the song.
    until: f64,
}

struct Sequencer {
    held: Vec<Held>,
    /// Pitch, blocks left, and whether it has to start.
    preview: Option<(u8, u32, bool)>,
}

impl Processor for Sequencer {
    fn process(&mut self, cx: &Context, p: &[f32], _: &Inputs, out: &mut [Signal]) {
        let out = &mut out[0];
        out.l.fill(0.0);
        out.r.fill(0.0);

        if let Some((pitch, left, start)) = self.preview {
            if start {
                out.note(NoteEvent { at: 0, pitch, vel: 0.8 });
            } else if left == 0 {
                out.note(NoteEvent { at: 0, pitch, vel: 0.0 });
            }
            self.preview = (left > 0).then(|| (pitch, left - 1, false));
        }

        if !cx.playing {
            for h in self.held.drain(..) {
                out.note(NoteEvent { at: 0, pitch: h.pitch, vel: 0.0 });
            }
            return;
        }

        let per_sample = (cx.to - cx.from) / BLOCK as f64;
        let place = |time: f64| (((time - cx.from) / per_sample) as usize).min(BLOCK - 1);
        self.held.retain(|h| {
            let on = h.until >= cx.to;
            if !on {
                out.note(NoteEvent { at: place(h.until), pitch: h.pitch, vel: 0.0 });
            }
            on
        });

        let pattern = &cx.patterns[(p[P::pattern as usize] as usize).min(cx.patterns.len() - 1)];
        let length = pattern.steps as f64;
        let swing = p[P::swing as usize] as f64 * 0.5;
        let transpose = p[P::transpose as usize].round() as i32;
        for note in &pattern.notes {
            let start = note.step as f64 + if note.step as u32 % 2 == 1 { swing } else { 0.0 };
            // how many times it has sounded before an instant: the end of a block
            // and the start of the next agree, so it never sounds twice
            let times = |t: f64| ((t - start) / length).ceil();
            let turn = times(cx.from);
            if times(cx.to) <= turn || turn < 0.0 {
                continue;
            }
            let time = turn * length + start;
            let pitch = (note.pitch as i32 + transpose).clamp(0, 127) as u8;
            let at = place(time);
            if let Some(old) = self.held.iter().position(|h| h.pitch == pitch) {
                self.held.swap_remove(old);
                out.note(NoteEvent { at, pitch, vel: 0.0 });
            }
            if self.held.len() < self.held.capacity() {
                out.note(NoteEvent { at, pitch, vel: note.vel });
                self.held.push(Held { pitch, until: time + (note.len * p[P::gate as usize]) as f64 });
            }
        }
        // where they coincide, first the ones that end
        out.notes.sort_unstable_by(|a, b| a.at.cmp(&b.at).then((a.vel > 0.0).cmp(&(b.vel > 0.0))));
    }

    fn preview(&mut self, pitch: u8) {
        self.preview = Some((pitch, 200, true));
    }
}

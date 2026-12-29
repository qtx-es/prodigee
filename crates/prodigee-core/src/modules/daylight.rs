//! To look at the sound: nothing of it changes.

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    show: choice("Shows", "Spectrum", &["both sides together", "middle and sides", "left and right"], 0),
    slope: lin("Slope", "Spectrum", 0.0, 6.0, 4.5, "dB/oct"),
    smooth: choice("Smooth", "Spectrum", &["no", "1/12 octave", "1/6 octave", "1/3 octave"], 1),
    fall: lin("Falls", "Spectrum", 5.0, 120.0, 40.0, "dB/s"),
    floor: lin("Floor", "Spectrum", -120.0, -48.0, -84.0, "dB"),
    average: choice("Average", "Spectrum", SWITCH, 1),
    peaks: choice("Peaks", "Spectrum", SWITCH, 0),
}

pub static SPEC: Spec = Spec {
    kind: "daylight",
    title: "Daylight",
    about: "To look at the sound, which goes through it as it is: put it in the insert of the master or after any module. Its spectrum with the slope that is wanted (4.5 dB/oct makes music look flat), its average and its peaks, and other tracks over it, in red where they cover each other; how wide it is and whether something is lost in mono, by bands; loudness and true peak; and the notes that sound, with their key and chord. It is for eyes: to know the same in numbers use `listen` and `find_key`.",
    color: [58, 74, 84],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "The whole mix", group: "Look", params: "" },
        Preset { name: "Middle and sides", group: "Look", params: "show=middle_and_sides smooth=1/6_octave" },
        Preset { name: "Every detail", group: "Look", params: "smooth=no fall=90 slope=3 floor=-110 peaks=on" },
        Preset { name: "The balance", group: "Look", params: "smooth=1/3_octave fall=12" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Daylight { loudness: Loudness::new(sr), peaks: Default::default(), top: 0.0, splits: Split::default(), playing: false, bands: [[0.0; 3]; 4] }),
};

/// What it tells: momentary, 3 seconds and whole loudness, the highest peak in
/// dB, and how alike both sides are, for all and for lows, mids and highs.
pub const ALIKE: usize = 4;

struct Daylight {
    loudness: Loudness,
    peaks: [TruePeak; 2],
    top: f64,
    splits: Split,
    playing: bool,
    /// Of all, the lows, the mids and the highs: both sides multiplied, and the
    /// power of each one.
    bands: [[f64; 3]; 4],
}

impl Processor for Daylight {
    fn process(&mut self, cx: &Context, _: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        // each time that the song starts it is measured again
        if cx.playing && !self.playing {
            self.loudness.reset();
            self.top = 0.0;
        }
        self.playing = cx.playing;
        let (l, r) = inputs.audio(0);
        let cut = Split::at(200.0, 3000.0, cx.sr);
        // half a second
        let keep = pole(0.5, cx.sr / BLOCK as f64);
        self.bands.iter_mut().flatten().for_each(|x| *x *= 1.0 - keep);
        for i in 0..BLOCK {
            let x = [l[i], r[i]];
            (out[0].l[i], out[0].r[i]) = (x[0], x[1]);
            self.loudness.tick(x, cx.sr);
            for (peak, x) in self.peaks.iter_mut().zip(x) {
                self.top = self.top.max(peak.tick(x));
            }
            let [low, mid, high] = self.splits.tick(x, &cut);
            for (band, [a, b]) in self.bands.iter_mut().zip([x, low, mid, high]) {
                band[0] += keep * a * b;
                band[1] += keep * a * a;
                band[2] += keep * b * b;
            }
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[0] = self.loudness.momentary;
        said[1] = self.loudness.short;
        said[2] = self.loudness.whole;
        said[3] = 20.0 * self.top.max(1e-6).log10();
        for (said, [both, a, b]) in said[ALIKE..].iter_mut().zip(self.bands) {
            // with nothing there, nothing is lost
            *said = if a + b < 1e-9 { 1.0 } else { both / (a * b).sqrt().max(1e-12) }.clamp(-1.0, 1.0);
        }
    }
}

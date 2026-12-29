//! The curves of the modules, in the numbers of the screen: the sound works with
//! 64 bits, and what is drawn with 32.

use prodigee_core::dsp;
use prodigee_core::modules::{amp, basil, comp, equalizer, filter, lightyear, reverb, skies, weather};
use prodigee_core::ops::Op;
use prodigee_core::tone;

/// Type, frequency, gain and Q.
pub type Fitted = [f32; 4];

fn up(x: &[f32]) -> Vec<f64> {
    x.iter().map(|x| *x as f64).collect()
}
fn down(x: Vec<f64>) -> Vec<f32> {
    x.into_iter().map(|x| x as f32).collect()
}

pub fn response(values: &[f32], band: Option<usize>, freqs: &[f32]) -> Vec<f32> {
    down(equalizer::response(&up(values), band, &up(freqs)))
}
pub fn has_gain(kind: f32) -> bool {
    equalizer::has_gain(kind as f64)
}
pub fn has_slope(kind: f32) -> bool {
    equalizer::has_slope(kind as f64)
}
pub fn fit(freqs: &[f32], want: &[f32], weight: &[f32], most: usize) -> Vec<Fitted> {
    tone::fit(&up(freqs), &up(want), &up(weight), most).into_iter().map(|b| b.map(|x| x as f32)).collect()
}
pub fn ops_to_put(id: &str, bands: &[Fitted], places: impl IntoIterator<Item = usize>) -> Vec<Op> {
    let bands: Vec<_> = bands.iter().map(|b| b.map(f64::from)).collect();
    tone::ops_to_put(id, &bands, places)
}
/// What each microphone of an amplifier hears, and what both make, in dB.
pub fn heard(values: &[f32], freqs: &[f32]) -> [Vec<f32>; 3] {
    amp::heard(&up(values), &up(freqs)).map(down)
}
pub fn squash(values: &[f32], level: f32) -> f32 {
    comp::curve(&up(values), level as f64) as f32
}
pub fn filtered(kind: usize, cutoff: f32, reso: f32, freq: f32) -> f32 {
    filter::response(kind, cutoff as f64, reso as f64, freq as f64) as f32
}
/// Seconds that each frequency lasts in the reverb.
pub fn fade(values: &[f32], freq: f32) -> f32 {
    reverb::fade(&up(values), freq as f64) as f32
}
/// How loud a sky is so many seconds after a hit, in dB.
pub fn sky(values: &[f32], t: f32) -> f32 {
    skies::seen(&up(values), t as f64) as f32
}
/// An oscillator of the synth with cables, along its turn.
pub fn turn(values: &[f32], osc: usize, turns: &[f32]) -> Vec<f32> {
    let values = up(values);
    turns.iter().map(|t| basil::seen(&values, osc, *t as f64) as f32).collect()
}
/// The sines of the additive synth: frequency and level in dB.
pub fn stars(values: &[f32], pitch: f32) -> Vec<(f32, f32)> {
    lightyear::seen(&up(values), pitch as f64).into_iter().map(|(f, a)| (f as f32, a as f32)).collect()
}
/// What a stage of the distortion makes of each level.
pub fn bent(values: &[f32], stage: usize, levels: &[f32]) -> Vec<f32> {
    let values = up(values);
    levels.iter().map(|x| weather::seen(&values, stage, *x as f64) as f32).collect()
}
/// The power of each part of the spectrum.
pub fn powers(x: &[f32]) -> Vec<f32> {
    let mut re = up(x);
    let mut im = vec![0.0; re.len()];
    dsp::fft(&mut re, &mut im);
    re.iter().zip(&im).map(|(a, b)| (a * a + b * b) as f32).collect()
}

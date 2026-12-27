use crate::dsp::Noise;
use crate::take::Take;
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Whole numbers, with the noise that hides their steps.
    Bits16,
    Bits24,
    /// As it is inside, also over 0 dB.
    Float,
}

/// To whole numbers, with the noise that hides their steps.
pub struct Whole {
    top: f64,
    noise: Noise,
}

impl Whole {
    pub fn new(bits: u32) -> Self {
        Whole { top: ((1 << (bits - 1)) - 1) as f64, noise: Noise::new(0x5eed) }
    }

    pub fn of(&mut self, x: f64) -> i32 {
        let dither = (self.noise.tick() + self.noise.tick()) * 0.5;
        // silence stays silent
        if x == 0.0 { 0 } else { (x * self.top + dither).round().clamp(-self.top, self.top) as i32 }
    }
}

/// Stereo.
pub fn write<T: Copy + Into<f64>>(out: &mut impl Write, sr: u32, left: &[T], right: &[T], format: Format) -> io::Result<()> {
    let bytes = match format {
        Format::Bits16 => 2,
        Format::Bits24 => 3,
        Format::Float => 4,
    };
    let frame = bytes * 2;
    let size = u32::try_from(left.len() as u64 * frame as u64).map_err(|_| io::Error::other("it does not fit in a WAV"))?;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + size).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&(if format == Format::Float { 3u16 } else { 1 }).to_le_bytes())?;
    out.write_all(&2u16.to_le_bytes())?;
    out.write_all(&sr.to_le_bytes())?;
    out.write_all(&(sr * frame).to_le_bytes())?;
    out.write_all(&(frame as u16).to_le_bytes())?;
    out.write_all(&(bytes as u16 * 8).to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&size.to_le_bytes())?;
    let mut whole = Whole::new(if format == Format::Bits16 { 16 } else { 24 });
    for (l, r) in left.iter().zip(right) {
        for x in [(*l).into(), (*r).into()] {
            match format {
                Format::Bits16 => out.write_all(&(whole.of(x) as i16).to_le_bytes())?,
                Format::Bits24 => out.write_all(&whole.of(x).to_le_bytes()[..3])?,
                Format::Float => out.write_all(&(x as f32).to_le_bytes())?,
            }
        }
    }
    Ok(())
}

/// 16, 24 or 32 bits, or 32 bits with decimals. Of more than two channels, the
/// first two.
pub fn read(data: &[u8]) -> Result<Take, String> {
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("it is not a WAV".into());
    }
    let u16_at = |x: &[u8], i: usize| u16::from_le_bytes([x[i], x[i + 1]]);
    let mut format = None;
    let mut at = 12;
    while at + 8 <= data.len() {
        let size = u32::from_le_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]) as usize;
        let body = &data[at + 8..data.len().min(at + 8 + size)];
        match &data[at..at + 4] {
            b"fmt " if body.len() >= 16 => {
                let mut kind = u16_at(body, 0);
                if kind == 0xfffe && body.len() >= 26 {
                    kind = u16_at(body, 24);
                }
                format = Some((kind, u16_at(body, 2) as usize, u32::from_le_bytes([body[4], body[5], body[6], body[7]]), u16_at(body, 14)));
            }
            b"data" => {
                let (kind, channels, sr, bits) = format.ok_or("its format is missing")?;
                if channels == 0 || !(8000..=384_000).contains(&sr) {
                    return Err("its format makes no sense".into());
                }
                let sample: fn(&[u8]) -> f32 = match (kind, bits) {
                    (1, 16) => |b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
                    (1, 24) => |b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
                    (1, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
                    (3, 32) => |b| {
                        let x = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                        if x.is_finite() { x } else { 0.0 }
                    },
                    _ => return Err(format!("WAV of {bits} bits and type {kind} are not understood")),
                };
                let bytes = bits as usize / 8;
                let frames = body.chunks_exact(bytes * channels);
                let (left, right) = frames.map(|f| (sample(f), sample(&f[if channels > 1 { bytes } else { 0 }..]))).unzip();
                return Ok(Take::new(sr as f32, left, right));
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    Err("it has no sound".into())
}

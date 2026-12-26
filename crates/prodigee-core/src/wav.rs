use crate::take::Take;
use std::io::{self, Write};

/// Stereo, 24 bits.
pub fn write(out: &mut impl Write, sr: u32, left: &[f32], right: &[f32]) -> io::Result<()> {
    let size = left.len() as u32 * 6;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + size).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&2u16.to_le_bytes())?;
    out.write_all(&sr.to_le_bytes())?;
    out.write_all(&(sr * 6).to_le_bytes())?;
    out.write_all(&6u16.to_le_bytes())?;
    out.write_all(&24u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&size.to_le_bytes())?;
    for (l, r) in left.iter().zip(right) {
        for x in [l, r] {
            let x = (x.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
            out.write_all(&x.to_le_bytes()[..3])?;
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

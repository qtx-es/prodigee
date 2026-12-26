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

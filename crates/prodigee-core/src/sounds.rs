//! Files of sound of others: FLAC, MP3, Ogg Vorbis, AAC and ALAC in their MP4,
//! AIFF, and the WAVs that `wav.rs` does not understand.

use crate::take::Take;
use crate::wav;
use std::io::Cursor;
use symphonia::core::errors::Error;
use symphonia::core::formats::{TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;

/// How their names end, without WAV.
pub const KINDS: [&str; 9] = ["flac", "mp3", "ogg", "oga", "m4a", "mp4", "aac", "aif", "aiff"];

/// Those that can be opened, for a dialog.
pub fn endings() -> Vec<&'static str> {
    ["wav"].into_iter().chain(KINDS).collect()
}

/// Nobody has a sample that long, and it would take all of the memory.
const LONGEST: usize = 48000 * 3600 * 3;

/// Of more than two channels, the first two.
pub fn read(data: &[u8]) -> Result<Take, String> {
    let ours = wav::read(data);
    if ours.is_ok() {
        return ours;
    }
    let stream = MediaSourceStream::new(Box::new(Cursor::new(data.to_vec())), Default::default());
    let not = |e: Error| match e {
        Error::Unsupported(_) => "it is not a sound that can be opened".to_string(),
        e => e.to_string(),
    };
    let mut format = symphonia::default::get_probe().probe(&Hint::new(), stream, Default::default(), Default::default()).map_err(not)?;
    let track = format.default_track(TrackType::Audio).ok_or("it has no sound")?;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("it has no sound")?;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(params, &Default::default()).map_err(not)?;
    let id = track.id;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut rate = None;
    let mut frames: Vec<f32> = Vec::new();
    // what is broken at the end does not take away what was before
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != id {
            continue;
        }
        let sound = match decoder.decode(&packet) {
            Ok(sound) => sound,
            Err(Error::DecodeError(_) | Error::IoError(_)) => continue,
            Err(_) => break,
        };
        let (sr, channels) = (sound.spec().rate(), sound.spec().channels().count());
        if channels == 0 || *rate.get_or_insert(sr) != sr {
            continue;
        }
        sound.copy_to_vec_interleaved(&mut frames);
        for frame in frames.chunks_exact(channels) {
            let get = |i: usize| frame.get(i).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
            left.push(get(0));
            right.push(get(if channels > 1 { 1 } else { 0 }));
        }
        if left.len() > LONGEST {
            return Err("it is too long".into());
        }
    }
    match rate {
        Some(sr) if (8000..=384_000).contains(&sr) && !left.is_empty() => Ok(Take::new(sr as f32, left, right)),
        _ => Err("it has no sound".into()),
    }
}

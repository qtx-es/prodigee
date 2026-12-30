//! One file per kind of module: its description and its sound.

pub mod acoustic;
pub mod audio;
pub mod bassline;
pub mod channel;
pub mod comp;
mod bends;
mod circuits;
pub mod daylight;
pub mod donna;
pub mod steeple;
pub mod basil;
pub mod plush;
pub mod crossroads;
pub mod neighbours;
pub mod lightyear;
pub mod rosin;
pub mod low_four;
pub mod density;
pub mod ladders;
pub mod merry;
pub mod skies;
pub mod weather;
pub mod drum_bus;
pub mod exciter;
pub mod heater;
pub mod preamp;
pub mod mic;
pub mod harmony;
pub mod deesser;
pub mod delay;
pub mod drive;
pub mod drums;
pub mod drums_808;
pub mod eq;
pub mod equalizer;
pub mod filter;
pub mod finisher;
pub mod gate;
pub mod graintable;
pub mod guitar;
pub mod real_guitar;
pub mod hand;
mod heads;
pub mod heat;
pub mod layers;
pub mod lfo;
pub mod knobs;
pub mod limiter;
pub mod beat_drum;
pub mod midi_out;
pub mod mixer;
pub mod modular;
pub mod modulation;
pub mod multiband;
pub mod output;
pub mod pads;
pub mod piano;
pub mod player;
pub mod prism;
pub mod reverb;
pub mod sampler;
pub mod saturator;
pub mod singer;
pub mod slicer;
pub mod stereo;
pub mod synth;
pub mod tape;
pub mod transient;
pub mod twin;
pub mod utility;
pub mod vocoder;
pub mod tuner;
pub mod sculptor;
pub mod amp;
pub mod space;
pub mod echo;
pub mod unison;
pub mod voices;
pub mod waves;
pub mod operators;
pub mod object;
pub mod organ;
pub mod electric;
pub mod elastic;
pub mod sweeper;
pub mod quartet;

/// Those that are a kit: the name of each piece and its note.
pub fn kit(kind: &str) -> Option<&'static [(&'static str, u8)]> {
    match kind {
        "drums" => Some(&drums::PADS),
        "drums_808" => Some(&drums_808::PADS),
        "beat_drum" => Some(&beat_drum::PADS),
        "neighbours" => Some(neighbours::PIECES),
        _ => None,
    }
}

/// The same of a module, which can have the pieces of a kit of the library.
pub fn kit_of(module: &crate::project::Module) -> Option<Vec<(&'static str, u8)>> {
    if module.kind == "sampler" {
        return crate::library::of(module).filter(|s| s.kit).map(|s| s.pieces.iter().map(|(name, key)| (name.as_str(), *key)).collect());
    }
    kit(&module.kind).map(<[_]>::to_vec)
}

pub use player::{arp, beat, chance, chords, drummer, four_minds, lanes, low_line, mutator, note_echo, note_tool, progress, stacked, steps};

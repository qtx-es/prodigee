//! What each module wears in a theme of machines: its sides, its plate, its knobs, its
//! lamp, what is printed on it and its sign. The sides say the family, and the rest which
//! one it is: no two are alike, and a test looks after it.

use crate::hue;
use crate::look;
use eframe::egui::*;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// The family.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    /// Synthesizers.
    Walnut,
    /// Instruments that are like a real one.
    Rosewood,
    /// Those that play notes for others.
    Oak,
    /// Drums and samplers.
    Ivory,
    /// Those that measure and hold: equalizers, dynamics, mixers.
    Steel,
    /// Amplifiers and all that burns.
    Hide,
    /// Time, space and what moves.
    Paint,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Top {
    Plain,
    /// A strip of brushed metal.
    Metal,
    /// Three lines that go all along.
    Lines,
    /// A strip of the second color.
    Band,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Knob {
    /// Black and fluted, with a line.
    Bakelite,
    /// Turned aluminium.
    Spun,
    /// A pointer.
    Beak,
    /// Black over a skirt of metal.
    Skirt,
    /// Of the color of old keys.
    Cream,
    /// With a cap of the second color.
    Cap,
    /// Small and round, with a dot.
    Dome,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Marks {
    Ticks,
    Dots,
    Arc,
}

/// What is painted on the plate, behind everything.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Art {
    None,
    Stripes,
    Sun,
    Rings,
    Waves,
    Grid,
    Dots,
    Pins,
    Peaks,
}

/// How a group of knobs is told from the others.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Frame {
    Line,
    Well,
    Rule,
    Corners,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Letter {
    Wide,
    Small,
    Machine,
    Slanted,
    Heavy,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dress {
    pub kind: &'static str,
    pub side: Side,
    pub plate: Color32,
    /// The second color.
    pub trim: Color32,
    pub top: Top,
    pub knob: Knob,
    pub marks: Marks,
    pub lamp: Color32,
    pub art: Art,
    pub frame: Frame,
    pub letter: Letter,
    /// In a square of 16: `l` a line by its points, `c` a circle and `d` a dot, with its radius.
    pub sign: &'static str,
}

const AMBER: u32 = 0xFFB757;
const RED: u32 = 0xFF8A78;
const LEAF: u32 = 0x9BE58F;
const SEA: u32 = 0x74E2D3;
const SKY: u32 = 0x9FCDFF;
const BULB: u32 = 0xFFE6B8;
const PLUM: u32 = 0xD6B8FF;
const ROSE: u32 = 0xFFA6C8;
const LEMON: u32 = 0xFFE36B;

macro_rules! wardrobe {
    ($($kind:literal $side:ident $plate:literal $trim:literal $top:ident $knob:ident $marks:ident $lamp:ident $art:ident $frame:ident $letter:ident $sign:literal;)*) => {
        &[$(Dress { kind: $kind, side: Side::$side, plate: hue::hex($plate), trim: hue::hex($trim), top: Top::$top, knob: Knob::$knob, marks: Marks::$marks, lamp: hue::hex($lamp), art: Art::$art, frame: Frame::$frame, letter: Letter::$letter, sign: $sign },)*]
    };
}

#[rustfmt::skip]
static ALL: &[Dress] = wardrobe! {
    // synthesizers
    "synth"       Walnut 0x262220 0xD9772F Metal Skirt    Ticks AMBER Stripes Line    Wide    "l1,12-1,4-8,12-8,4-15,12-15,4";
    "twin"        Walnut 0x3B1C18 0xE3B04B Lines Spun     Ticks AMBER Stripes Well   Slanted "l1,4-6,4-9,13 l5,4-10,4-14,13";
    "modular"     Walnut 0xC6C0B4 0x35302B Plain Beak     Ticks RED   Grid   Line    Machine "c3,4,2 c13,4,2 c8,12,2 l4,6-7,10 l12,6-9,10";
    "graintable"  Walnut 0x1D3327 0xB9D66B Plain Dome     Dots  LEAF  Dots   Corners Small   "d3,11,1 d5,7,1.2 d8,4,1.5 d11,7,1.2 d13,11,1 d8,9,1 d6,13,.8 d10,13,.8";
    "bassline"    Walnut 0xCFCAC0 0xC23B2C Lines Spun     Arc   RED   None   Rule    Small   "l2,12-5,12-5,5-8,5-8,12-11,12-11,8-14,8";
    "layers"      Walnut 0x1B2B42 0xE6DCC4 Band  Cream    Ticks SKY   Pins   Well    Wide    "l8,2-14,5-8,8-2,5-8,2 l2,8-8,11-14,8 l2,11-8,14-14,11";
    "operators"   Walnut 0x3A2A20 0x3FA796 Plain Cap      Arc   SEA   Waves  Corners Machine "c5,5,3 c11,11,3 l7,7-9,9 c11,5,1.5 c5,11,1.5";
    "object"      Walnut 0xC8AD7E 0x5B3A20 Plain Beak     Dots  BULB  Rings  Rule    Slanted "l8,2-14,8-8,14-2,8-8,2 l2,8-14,8 l8,2-6,8-8,14";
    "prism"       Walnut 0x0E3B46 0xFF7FA6 Plain Dome     Arc   ROSE  Peaks   Rule    Small   "l8,3-14,13-2,13-8,3 l1,7-6,8 l10,8-15,5 l10.5,9-15,8 l11,10-15,11";
    "donna"       Walnut 0x471A2A 0xE8B7A0 Metal Bakelite Ticks ROSE  Sun    Line    Slanted "l3,14-4,9-3,4-7,2-11,4-10,8-13,14 c7,6,1.3 l3,14-13,14";
    "steeple"     Walnut 0x222650 0xE9D9A6 Plain Skirt    Dots  BULB  Peaks  Corners Wide    "l8,1-8,4 l6.5,2.5-9.5,2.5 l4,14-4,8-8,4-12,8-12,14-4,14 l7,14-7,11-9,11-9,14";
    "basil"       Walnut 0x1F3A1C 0xF0E6C8 Band  Spun     Dots  LEAF  Waves  Line    Slanted "l8,14-8,8 l8,9-3,8-2,3-7,4-8,9 l8,8-9,3-14,2-13,7-8,8";
    "plush"       Walnut 0xE0B9C4 0x6B2C57 Plain Cap      Dots  ROSE  Dots   Well    Heavy   "c4.5,4.5,2.7 c11.5,4.5,2.7 c4.5,11.5,2.7 c11.5,11.5,2.7";
    "lightyear"   Walnut 0x10182C 0x7FA6FF Plain Dome     Ticks PLUM  Sun    Rule    Wide    "l8,1-9,7-15,8-9,9-8,15-7,9-1,8-7,7-8,1 d13,3,.8 d3,13,.8";
    // like real ones
    "piano"       Rosewood 0x17151A 0xD8B25A Band Spun    Ticks BULB  None   Rule    Slanted "l2,13-2,5-7,3-10,6-14,8-14,13-2,13 l5,13-5,10 l8,13-8,10 l11,13-11,10";
    "electric"    Rosewood 0xB9DCD6 0x9C2F2A Lines Cream    Ticks ROSE  None    Line    Slanted "l6,2-6,14 l10,2-10,14 l6,2-10,2 l3,14-13,14 l2,6-4,6 l2,9-4,9 l12,6-14,6 l12,9-14,9";
    "real_guitar" Rosewood 0x7A2414 0xF0B24E Plain Skirt    Ticks AMBER Sun     Rule    Slanted "c6,10.5,4 c8.5,7,2.6 l9.5,6-14,1.5 l5,10-7,12 l13,1-15,3";
    "guitar"      Rosewood 0x8FC0B8 0xF4ECD8 Plain Cream  Ticks SEA   None   Corners Slanted "l3,14-2,10-5,8-4,4-6,6-9,5-15,1 l3,14-8,13-8,10-10,8 d6,10,1";
    "organ"       Rosewood 0xC9A068 0x3E2413 Band  Bakelite Dots  AMBER Pins    Well    Heavy   "l2,2-2,9 l5,2-5,13 l8,2-8,7 l11,2-11,11 l14,2-14,5 d2,10,1.2 d5,14,1.2 d8,8,1.2 d11,12,1.2 d14,6,1.2";
    "mallets"     Rosewood 0xCDA06A 0x6B2E1B Band Beak    Dots  BULB  Pins   Rule    Small   "l2,3-2,13 l5,4-5,12 l8,5-8,11 l11,6-11,10 l7,15-13,3 d13.5,2.5,1.5";
    "world"       Rosewood 0xE0A868 0x1C5A60 Lines Beak     Dots  SEA   Rings   Corners Heavy   "c8,8,6 l2,8-14,8 l8,2-5,8-8,14 l8,2-11,8-8,14";
    "choir"       Rosewood 0x35264A 0xE9D8F2 Plain Cream  Arc   PLUM  Waves  Rule    Wide    "c8,4,2 c3.5,6,1.6 c12.5,6,1.6 l5,14-5,10-8,8-11,10-11,14 l1,14-1,11-3.5,9.5 l15,14-15,11-12.5,9.5";
    "singer"      Rosewood 0xE8C9B8 0xA8324A Band Spun    Dots  ROSE  None   Line    Slanted "l5,7-5,4-6,2-10,2-11,4-11,7-10,9-6,9-5,7 l3,7-3.5,10-8,12-12.5,10-13,7 l8,12-8,15 l5,15-11,15";
    "rosin"       Rosewood 0x54230F 0xF0C27A Metal Dome   Dots  AMBER Waves  Rule    Slanted "l5,2-4,5-6,8-4,11-5,14-11,14-12,11-10,8-12,5-11,2-5,2 l8,1-8,15 l1,12-15,5";
    "low_four"    Rosewood 0x2C2A26 0x6FA3A8 Plain Bakelite Arc  SEA   Pins   Corners Heavy   "l3,1-3,15 l6.3,1-6.3,15 l9.7,1-9.7,15 l13,1-13,15 l1,5-15,5 l1,11-15,11";
    // amplifiers and all that burns
    "crossroads"  Hide 0xD5B98C 0x5C3317 Lines Beak       Ticks AMBER Grid   Line    Heavy   "l6,1-6,6-1,6 l10,1-10,6-15,6 l6,15-6,10-1,10 l10,15-10,10-15,10";
    "neighbours"  Hide 0x1C1A19 0xE6C98A Band  Skirt      Ticks RED   Grid   Well    Heavy   "l1,14-1,7-5,3-9,7-9,14-1,14 l11,6-13,4 l11.5,9-15,9 l11,12-13,14";
    "amp"         Hide 0x2A2320 0xB88A48 Metal Beak       Ticks AMBER Grid   Rule    Slanted "l2,2-14,2-14,14-2,14-2,2 l2,5-14,5 c8,9.7,3 d8,9.7,1";
    "grinder"     Hide 0xECCB3C 0x2A2118 Lines Bakelite Ticks AMBER Peaks   Corners Heavy   "c8,8,4 l8,1-8,4 l8,12-8,15 l1,8-4,8 l12,8-15,8 l3,3-5,5 l11,11-13,13 l13,3-11,5 l5,11-3,13";
    "preamp"      Hide 0x18406A 0xE9E2D0 Lines Spun       Ticks BULB  None   Well    Heavy   "l1,10-3,14-13,14-15,10-1,10 l8,10-8,2 l8,3-13,8-8,8 l7,4-3,8-7,8";
    "mic"         Hide 0xA9B5AE 0x3A2A33 Metal Dome        Dots  ROSE  Grid   Line    Slanted "l5,8-5,4-6,2-10,2-11,4-11,8-10,10-6,10-5,8 l5,5-11,5 l5,7.5-11,7.5 l8,10-8,15 l5,15-11,15";
    "heater"      Hide 0x5E2013 0xFFB26B Plain Beak       Arc   AMBER Pins   Well    Small   "l4,15-3,11-5,8-4,4-7,6-8,1-12,6-11,8-13,11-12,15 l7,15-7,12-8.5,10-10,12-10,15";
    "saturator"   Hide 0xE39A45 0x6B3414 Plain Bakelite Dots  AMBER Sun     Line    Wide    "l1,13-4,13-6,10-8,6-10,3-12,3-15,3 l1,8-15,8";
    "tape"        Hide 0xBFB6A4 0x7A3B2A Band  Skirt      Dots  BULB  Rings  Rule    Machine "c4.5,6,3.5 c11.5,6,3.5 d4.5,6,1 d11.5,6,1 l2,9-5,13-11,13-14,9";
    "drive"       Hide 0x741A17 0xF4E7CF Plain Cream      Dots  RED   Peaks  Line    Heavy   "l9,1-3,9-7,9-6,15-13,6-9,6-9,1";
    "heat"        Hide 0x331612 0xF07F2E Lines Cap        Arc   RED   Peaks  Well    Wide    "l3,14-2,10-4,6-5,9-6,14 l7,14-6.5,8-8,2-10,8-9.5,14 l11,14-11,9-12,6-14,10-13,14";
    "weather"     Hide 0x2B313B 0xE9D14E Plain Cap        Dots  LEMON Stripes Corners Slanted "l4,8-2,7-2,4-5,3-7,1-11,2-12,4-14,5-14,8-12,8 l9,6-6,10-9,10-7,15";
    // drums and samplers
    "drums"       Ivory 0xE9A13B 0x2B211A Band  Bakelite  Ticks AMBER None   Line    Heavy   "l2,5-2,11-8,14-14,11-14,5 c8,5,3 l2,5-8,2-14,5-8,8-2,5";
    "drums_808"   Ivory 0x2A2928 0xF07C2B Lines Cap       Ticks RED   None   Rule    Machine "l1,5-1,11 l4,5-4,11 l7,5-7,11 l10,5-10,11 l13,5-13,11 d1,13,1 d7,13,1 d13,13,1";
    "beat_drum"   Ivory 0xD9C7A8 0x8A4B2D Metal Cream     Dots  BULB  Pins   Corners Small   "l2,2-14,2-14,14-2,14-2,2 d5,5,1.4 d11,5,1.4 d5,11,1.4 d11,11,1.4 d8,8,1.4";
    "pads"        Ivory 0x3A3835 0xD94F3D Plain Dome      Dots  RED   Grid   Well    Heavy   "l2,2-7,2-7,7-2,7-2,2 l9,2-14,2-14,7-9,7-9,2 l2,9-7,9-7,14-2,14-2,9 l9,9-14,9-14,14-9,14-9,9";
    "sampler"     Ivory 0xCBD0C2 0x3E4A33 Band  Bakelite  Dots  LEAF  Grid   Well    Machine "l2,2-12,2-14,4-14,14-2,14-2,2 l5,2-5,6-11,6-11,2 l4,14-4,9-12,9-12,14";
    "elastic"     Ivory 0x1C403A 0xF2C14E Plain Spun      Arc   SEA   Waves  Well    Slanted "l1,8-3,3-5,13-6.5,3-8,13-9.5,3-11.5,13-13.5,3-15,8";
    "slicer"      Ivory 0xEE9C74 0x40201A Lines Dome      Ticks AMBER Stripes Corners Heavy   "l1,8-3,5-5,11-7,8 l9,8-11,4-13,12-15,8 l8,1-8,4 l8,6-8,10 l8,12-8,15";
    "drum_bus"    Ivory 0xC8D66E 0xA32A45 Plain Cap       Ticks LEAF  Dots   Line    Small   "l4,6-5,15-11,15-12,6-4,6 l8,6-10,1-13,1 c5.5,3.5,2 d7,10,1 d9.5,12,1";
    // those that play notes
    "arp"         Oak 0xBFD8D2 0x1E4C4A Band  Spun        Ticks SEA   Pins   Rule    Small   "l1,14-4,14-4,10-7,10-7,6-10,6-10,2-14,2";
    "chords"      Oak 0xEAD9A8 0x7A4A1C Plain Skirt       Ticks BULB  Rings  Line    Slanted "d4,12,2 d4,8,2 d4,4,2 l6,12-6,1 l9,5-14,5 l9,8-14,8 l9,11-14,11";
    "note_echo"   Oak 0x203450 0xF1E4C4 Lines Dome        Ticks SKY   Rings  Line    Small   "d3,11,2 l5,11-5,3 d8,12,1.5 l9.5,12-9.5,6 d12.5,13,1 l13.5,13-13.5,9";
    "note_tool"   Oak 0xDAD6CC 0x4C6B8A Plain Bakelite    Dots  SKY   None   Corners Machine "d5,12,2.2 l7,12-7,2-12,4 l10,9-14,13 l14,9-10,13";
    "chance"      Oak 0x4B1E3D 0xF5D7E3 Plain Cream       Dots  ROSE  Dots   Rule    Heavy   "l3,3-13,3-13,13-3,13-3,3 d5.5,5.5,1.1 d10.5,5.5,1.1 d8,8,1.1 d5.5,10.5,1.1 d10.5,10.5,1.1";
    "drummer"     Oak 0xD98E4E 0x3B1E12 Metal Beak        Ticks AMBER Sun    Well    Heavy   "l2,2-10,11 l14,2-6,11 l3,11-13,11-12,15-4,15-3,11";
    "lanes"       Oak 0xB3C8DE 0x23374E Lines Cap         Ticks SKY   Grid   Rule    Machine "l1,3-9,3 l1,7-14,7 l1,11-6,11 l1,15-11,15 d11,3,1.2 d8,11,1.2";
    "beat"        Oak 0x2F1C16 0xF08A3C Band  Spun     Ticks AMBER Grid    Corners Wide    "d2.5,4,1.5 d6.2,4,.7 d9.8,4,1.5 d13.5,4,.7 d2.5,8,.7 d6.2,8,1.5 d9.8,8,.7 d13.5,8,1.5 d2.5,12,1.5 d6.2,12,1.5 d9.8,12,.7 d13.5,12,.7";
    "steps"       Oak 0x24402C 0xE8E0C4 Metal Skirt       Ticks LEAF  None   Well    Machine "l1,14-1,10-4,10-4,14 l5,14-5,5-8,5-8,14 l9,14-9,8-12,8-12,14 l13,14-13,2-15,2-15,14";
    "stacked"     Oak 0xA9CFA2 0x1F3B22 Plain Beak        Arc   LEAF  Pins   Line    Heavy   "l2,13-7,13 l2,10-7,10 l2,7-7,7 l9,9-14,9 l9,6-14,6 l9,3-14,3";
    "progress"    Oak 0xE6CB5E 0x3A2C10 Lines Spun        Dots  LEMON None   Rule    Slanted "c3,8,2 c8,3,2 c13,8,2 l4.5,6.5-6.5,4.5 l9.5,4.5-11.5,6.5 l11,8-5,8 l7,6.5-5,8-7,9.5";
    "low_line"    Oak 0x2B2347 0xB8A2E8 Metal Dome        Arc   PLUM  Waves  Corners Heavy   "l1,4-15,4 l1,8-15,8 l1,12-15,12 d4,12,1.7 d8,10,1.7 d12,12,1.7";
    "four_minds"  Oak 0x17403F 0xF29F5C Plain Cap         Dots  SEA   Rings  Well    Small   "c5,5,3.5 c11,5,3.5 c5,11,3.5 c11,11,3.5 d8,8,1";
    "mutator"     Oak 0xDDB6D2 0x5A1F4A Band  Dome        Arc   ROSE  Waves  Line    Slanted "l3,2-5,5-11,11-13,14 l13,2-11,5-5,11-3,14 l5,5-11,5 l5,11-11,11 l7.5,8-8.5,8";
    "midi_out"    Oak 0x2F5443 0xC9D8B8 Plain Dome     Ticks LEAF  None    Line    Machine "c8,8,6.5 d4.5,8,1 d5.5,5.3,1 d8,4.3,1 d10.5,5.3,1 d11.5,8,1 l6.5,14-9.5,14";
    // what moves, time and space
    "lfo"         Paint 0xD0BEE6 0x3E2766 Plain Spun      Dots  PLUM  Waves  Line    Small   "l1,8-2.5,4-4.5,3-6.5,5-8,8-9.5,11-11.5,13-13.5,12-15,8";
    "twolfo"      Paint 0x32215A 0xF0A5D0 Band  Cream     Dots  PLUM  Waves  Well    Wide    "l1,5-3,2-6,5-9,8-12,5-15,2 l1,11-3,8-6,11-9,14-12,11-15,8";
    "curve"       Paint 0x4A2A6E 0xFFE08A Lines Bakelite  Dots  LEMON Grid   Rule    Machine "l1,13-4,13-4,8-7,11-7,4-10,7-10,2-15,6";
    "curves"      Paint 0x1A3252 0xF0B95A Metal Cream     Arc   AMBER Pins   Corners Machine "l1,14-5,4-8,9-11,2-15,14 d5,4,1.4 d8,9,1.4 d11,2,1.4";
    "blend"       Paint 0xB49ADB 0x2A1842 Metal Cap       Ticks PLUM  None   Well    Heavy   "l1,3-6,8-1,13 l6,8-15,8 l12,5-15,8-12,11";
    "trigate"     Paint 0x2C4022 0xC6E26E Lines Beak      Arc   LEAF  Stripes Well   Heavy   "l1,13-1,6-4,6-4,13 l6.5,13-6.5,3-9.5,3-9.5,13 l12,13-12,8-15,8-15,13";
    "retro"       Paint 0xC59A6D 0x3F2415 Plain Cream     Dots  AMBER Rings  Well    Slanted "c8,8,6.5 l8,4-8,8-5,10 l1,3-1.5,7-5,6";
    "space"       Paint 0x1A2444 0xA9BDE8 Metal Dome      Dots  SKY   Rings  Line    Wide    "l1,2-15,2-15,14-1,14-1,2 l5,5-11,5-11,11-5,11-5,5 l1,2-5,5 l15,2-11,5 l1,14-5,11 l15,14-11,11";
    "echo"        Paint 0x9FD0CF 0x15494C Metal Beak      Dots  SEA   Rings  Rule    Heavy   "l2,2-2,14 l5,4-5,12 l8,5.5-8,10.5 l11,6.5-11,9.5 l14,7.4-14,8.6";
    "delay"       Paint 0x0F4349 0xF2D9A0 Plain Bakelite  Ticks SEA   Waves  Corners Slanted "d3,8,1.4 l5.5,4.5-6.5,8-5.5,11.5 l8.5,3-10,8-8.5,13 l11.5,1.5-13.5,8-11.5,14.5";
    "unison"      Paint 0xD8A3C6 0x4A1E40 Lines Beak      Dots  ROSE  Pins   Rule    Wide    "l1,5-5,3-10,6-15,4 l1,8-5,6-10,9-15,7 l1,11-5,9-10,12-15,10";
    "sweeper"     Paint 0x241B4A 0x6EE0D0 Plain Spun      Arc   SEA   Stripes Line   Slanted "l1,14-4,5-7,12-9,4-11,10-13,3-15,9";
    "quartet"     Paint 0xAEB6E8 0x232A66 Band  Bakelite  Arc   SKY   Dots   Rule    Slanted "d3,12,1.8 l4.6,12-4.6,4 d7,10,1.8 l8.6,10-8.6,2 d11,13,1.8 l12.6,13-12.6,5 l4.6,4-8.6,2-12.6,5";
    "vocoder"     Paint 0x3A2542 0xE6B64C Lines Spun      Arc   LEMON Grid   Corners Heavy   "l3,14-3,6-6,2-10,2-13,6-13,14 l5,8-7,8 l9,8-11,8 l5,11-11,11 l5,13-11,13";
    "tuner"       Paint 0x173A3C 0xE9E3CF Metal Spun      Dots  LEAF  None   Rule    Small   "l5,1-5,7-8,9-11,7-11,1 l8,9-8,15";
    "harmony"     Paint 0xE4D7B2 0x7B3A5C Band  Cream     Arc   PLUM  Pins   Line    Wide    "l3,13-3,3-7,2-7,11 l11,14-11,5-14,4-14,12 d2,13,1.4 d6,11,1.4 d10,14,1.4 d13,12,1.4";
    "filter"      Paint 0x5FB3BF 0x0E2F36 Plain Skirt     Arc   SEA   Waves  Well    Wide    "l1,5-7,5-9,2-11,5-15,14";
    "modulation"  Paint 0x44225F 0x8FE0C8 Metal Beak      Arc   PLUM  Rings  Line    Slanted "c6,8,4.5 c10,8,4.5 d8,8,1";
    "ladders"     Paint 0x2B2560 0xF4C95D Band  Skirt     Arc   LEMON Pins   Well    Machine "l2,15-4,1 l6,15-6.5,1 l3,11-6,11 l3.4,7-6.2,7 l3.8,3-6.4,3 l10,1-9.5,15 l12,1-14,15 l9.6,3-12.3,3 l9.7,7-12.9,7 l9.6,11-13.5,11";
    "merry"       Paint 0xE7B486 0x8C2F22 Band  Cream     Ticks AMBER Sun    Corners Slanted "l1,6-8,1-15,6-1,6 l8,6-8,14 l3,6-3,11 l13,6-13,11 l2,14-14,14 d3,12,1 d13,12,1";
    "reverb"      Paint 0x2A3266 0xE7E2F4 Plain Cream     Ticks SKY   Rings  Well    Slanted "l3,14-3,7-5,3-8,1-11,3-13,7-13,14 l5.5,14-5.5,8-8,5-10.5,8-10.5,14 l1,14-15,14";
    "skies"       Paint 0xA8C4EA 0x2B3F78 Plain Dome      Dots  SKY   Sun    Rule    Wide    "l3,11-1,9-3,6-5,7-7,3-11,4-12,7-15,8-14,11-3,11 l4,14-12,14";
    "stereo"      Paint 0xC2DADB 0x24565C Lines Skirt     Dots  SEA   None   Corners Wide    "l1,8-5,8 l3,5.5-1,8-3,10.5 l15,8-11,8 l13,5.5-15,8-13,10.5 l8,2-8,14";
    // those that measure and hold
    "channel"     Steel 0x34373B 0xC9C4B8 Plain Cap       Ticks BULB  None   Well    Wide    "l4,1-4,15 l2,6-6,6 l12,1-12,15 l10,10-14,10";
    "output"      Steel 0x3A3B3E 0xD9B25C Metal Spun     Ticks BULB  None    Rule    Wide    "l2,13-2,4-8,8-14,4-14,13-2,13 d8,4,1.2";
    "mixer"       Steel 0xBCC3CB 0x2C3E55 Band  Cap       Ticks SKY   Pins   Rule    Heavy   "l2,2-2,14 l6,2-6,14 l10,2-10,14 l14,2-14,14 d2,10,1.5 d6,5,1.5 d10,8,1.5 d14,4,1.5";
    "mixer14"     Steel 0x15294A 0xF2A24B Band  Cap      Dots  AMBER Pins    Well    Machine "l2,2-2,14 l5,2-5,14 l8,2-8,14 l11,2-11,14 l14,2-14,14 l1,5-3,5 l4,9-6,9 l7,6-9,6 l10,11-12,11 l13,4-15,4";
    "gain"        Steel 0x8A2119 0xF1E5D0 Plain Spun     Ticks RED   None    Line    Wide    "l8,14-8,2 l3.5,6.5-8,2-12.5,6.5";
    "pump"        Steel 0x223A47 0xF0D9A8 Band  Beak      Ticks SKY   Waves  Line    Heavy   "l1,3-3,13-6,6-8,3 l8,3-10,13-13,6-15,3";
    "knobs"       Steel 0x4A3F1C 0xF2DE9A Metal Bakelite Ticks LEMON None    Corners Heavy   "c5,5,3.5 c11.5,11.5,3 l5,5-5,2 l11.5,11.5-13.5,9.5";
    "audio"       Steel 0x24394F 0xE24B3B Metal Skirt     Arc   SKY   None   Line    Small   "l1,8-3,6-4,10-6,3-8,13-10,4-12,11-13,7-15,8";
    "eq"          Steel 0x24485F 0xE8DCC0 Plain Spun     Ticks SKY   Grid    Line    Heavy   "l1,8-4,8-6,3-8,8-10,12-12,8-15,8";
    "equalizer"   Steel 0x182734 0x6FC2F0 Plain Dome      Arc   SKY   Grid   Well    Wide    "l1,13-4,13-6,5-8,9-11,2-13,10-15,10 d6,5,1.3 d11,2,1.3";
    "comp"        Steel 0xC9C08F 0x33311A Metal Skirt     Ticks LEAF  None   Line    Heavy   "l2,14-8,8-14,6 l2,2-2,14-14,14";
    "multiband"   Steel 0x23443A 0xE9B949 Lines Skirt     Arc   LEAF  Pins   Rule    Heavy   "l1,14-1,8-4,8-4,14 l4,8-4,4-8,4-8,14 l8,6-12,6-12,14 l12,10-15,10-15,14";
    "deesser"     Steel 0xE4B4CC 0x6E2350 Plain Skirt     Ticks ROSE  Waves  Rule    Small   "l12,3-9,1-5,2-4,5-7,7.5-10,8.5-12,11-10,14-6,15-3,13 l1,8-15,8";
    "gate"        Steel 0x7FA9A6 0x17383C Plain Bakelite Ticks SEA   None    Well    Small   "l2,15-2,3-8,1-14,3-14,15 l5,15-5,4 l8,15-8,3 l11,15-11,4 l2,9-14,9";
    "limiter"     Steel 0x521636 0xF3C3D8 Band  Spun      Arc   ROSE  Stripes Rule   Heavy   "l1,3-15,3 l1,13-4,6-7,3 l9,3-12,8-15,12";
    "transient"   Steel 0xE58A62 0x3C1710 Plain Beak      Ticks RED   Peaks  Rule    Heavy   "l1,14-4,14-5,1-7,9-10,12-15,14";
    "finisher"    Steel 0xD9B667 0x3B2A10 Band  Skirt     Ticks BULB  Sun    Line    Slanted "l3,1-3,15 l3,2-14,2-11,5.5-14,9-3,9 l6.5,2-6.5,9 l10,2-10,9";
    "daylight"    Steel 0xDDE3E2 0xE0872B Plain Cream     Dots  LEMON Sun    Corners Wide    "c8,8,3 l8,1-8,3 l8,13-8,15 l1,8-3,8 l13,8-15,8 l3,3-4.5,4.5 l11.5,11.5-13,13 l13,3-11.5,4.5 l4.5,11.5-3,13";
    "density"     Steel 0xA8C480 0x2C4420 Plain Skirt    Arc   LEAF  Rings   Corners Heavy   "l5,1-11,1 l8,1-8,5 l5,5-11,5-11,14-5,14-5,5 l11,12-14,12-14,8 l3,15-13,15";
    "exciter"     Steel 0xC5AEE0 0x4A2C70 Lines Dome      Ticks PLUM  Dots   Well    Slanted "l5,2-6,6-10,7-6,8-5,12-4,8-0.5,7-4,6-5,2 l12,8-12.5,10.5-15,11-12.5,11.5-12,14-11.5,11.5-9,11-11.5,10.5-12,8";
};

/// For the plugins of others, that have no dress of their own: each one the same always.
const PLUG: &str = "l5,1-5,5 l11,1-11,5 l3,5-13,5-13,8-10,11-6,11-3,8-3,5 l8,11-8,15";

impl Dress {
    /// The back of what is written in its head.
    pub fn top(&self) -> Color32 {
        match self.top {
            Top::Metal => hue::hex(METAL),
            Top::Band => self.trim,
            Top::Plain | Top::Lines => self.plate,
        }
    }

    /// Behind, its plate is not painted: there is only a little of its color.
    pub fn behind(&self) -> Color32 {
        look::mix(self.plate, hue::hex(0x24211E), 0.8)
    }
}

const METAL: u32 = 0xC4BEB2;

/// What can be read over a plate of that color.
pub fn printed(back: Color32) -> Color32 {
    let light = 0.299 * back.r() as f32 + 0.587 * back.g() as f32 + 0.114 * back.b() as f32;
    if light > 130.0 { hue::hex(0x17120E) } else { hue::hex(0xFBF3E2) }
}

pub fn of(kind: &str) -> &'static Dress {
    static BY: OnceLock<HashMap<&'static str, &'static Dress>> = OnceLock::new();
    if let Some(d) = BY.get_or_init(|| ALL.iter().map(|d| (d.kind, d)).collect()).get(kind) {
        return d;
    }
    // what it takes from others are its colors and its knobs, by its name
    static PLUGS: OnceLock<Vec<Dress>> = OnceLock::new();
    let plugs = PLUGS.get_or_init(|| ALL.iter().map(|d| Dress { kind: "", side: Side::Steel, top: Top::Metal, sign: PLUG, ..*d }).collect());
    let n = kind.bytes().fold(5381usize, |h, b| h.wrapping_mul(33) ^ b as usize);
    &plugs[n % plugs.len()]
}

/// A sign of 16 by 16, by its description.
pub fn sign(painter: &Painter, rect: Rect, what: &str, color: Color32) {
    let k = rect.width() / 16.0;
    let pen = Stroke::new((1.35 * k).max(1.0), color);
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * k;
    for part in what.split(' ').filter(|p| !p.is_empty()) {
        let (how, rest) = part.split_at(1);
        let numbers = |text: &str| text.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<f32>>();
        match (how, numbers(rest).as_slice()) {
            ("l", _) => _ = painter.add(Shape::line(rest.split('-').map(numbers).filter(|p| p.len() == 2).map(|p| at(p[0], p[1])).collect(), pen)),
            ("c", [x, y, r]) => _ = painter.circle_stroke(at(*x, *y), r * k, pen),
            ("d", [x, y, r]) => _ = painter.circle_filled(at(*x, *y), r * k, color),
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Skin {
    Wood,
    Brushed,
    /// Paint with its grain, or leather if it is seen large.
    Rough,
}

/// Made here once, in grey: what covers it gives the color.
fn skin(ctx: &Context, which: Skin) -> TextureId {
    let key = Id::unique(("skin", which));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(key)) {
        return t.id();
    }
    const N: usize = 256;
    let mut seed = 0x9E37_79B9u32 ^ which as u32;
    let mut dice = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut x = vec![0f32; N * N];
    // each layer is noise drawn out along the grain, that closes on itself
    let mut layer = |x: &mut [f32], along: usize, across: usize, much: f32, upright: bool| {
        let (w, h) = (N / across, N / along);
        let grid: Vec<f32> = (0..w * h).map(|_| dice() - 0.5).collect();
        for a in 0..N {
            for b in 0..N {
                let (fa, fb) = (a as f32 / along as f32, b as f32 / across as f32);
                let (ia, ib, ka, kb) = (fa as usize, fb as usize, fa.fract(), fb.fract());
                let g = |a: usize, b: usize| grid[(a % h) * w + b % w];
                let v = (g(ia, ib) * (1.0 - kb) + g(ia, ib + 1) * kb) * (1.0 - ka) + (g(ia + 1, ib) * (1.0 - kb) + g(ia + 1, ib + 1) * kb) * ka;
                x[if upright { a * N + b } else { b * N + a }] += v * much;
            }
        }
    };
    match which {
        Skin::Wood => {
            for (along, across, much) in [(128, 32, 0.45), (128, 8, 0.4), (64, 2, 0.34), (32, 1, 0.2)] {
                layer(&mut x, along, across, much, true);
            }
        }
        Skin::Brushed => {
            for (along, across, much) in [(128, 1, 0.12), (32, 1, 0.09), (128, 64, 0.05)] {
                layer(&mut x, along, across, much, false);
            }
        }
        Skin::Rough => {
            for (along, across, much) in [(2, 2, 0.08), (1, 1, 0.09), (64, 64, 0.012)] {
                layer(&mut x, along, across, much, true);
            }
        }
    }
    let base = if which == Skin::Wood { 0.8 } else { 0.93 };
    let pixels = x.iter().map(|v| Color32::from_gray(((base + v).clamp(0.2, 1.0) * 255.0) as u8)).collect();
    let texture = ctx.load_texture("skin", ColorImage::new([N, N], pixels), TextureOptions::LINEAR_REPEAT);
    let id = texture.id();
    ctx.data_mut(|d| d.insert_temp(key, texture));
    id
}

fn cover(painter: &Painter, rect: Rect, round: impl Into<CornerRadius>, which: Skin, color: Color32, from: Vec2, scale: f32) {
    let uv = Rect::from_min_size((from / 256.0).to_pos2(), rect.size() / 256.0 / scale);
    painter.add(epaint::RectShape::filled(rect, round, color).with_texture(skin(painter.ctx(), which), uv));
}

pub fn metal(painter: &Painter, rect: Rect, round: impl Into<CornerRadius>) {
    cover(painter, rect, round, Skin::Brushed, hue::hex(METAL), vec2(0.0, 40.0), 1.0);
}

/// From above to below.
fn fade(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    for (p, c) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bottom), (rect.left_bottom(), bottom)] {
        mesh.colored_vertex(p, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
}

fn screw(painter: &Painter, at: Pos2, turned: f32) {
    painter.circle_filled(at + vec2(0.0, 0.8), 3.9, Color32::from_black_alpha(120));
    painter.circle(at, 3.4, hue::hex(0xB9B2A5), Stroke::new(0.8, hue::hex(0x6E685E)));
    let way = Vec2::angled(turned) * 2.3;
    painter.line_segment([at - way, at + way], Stroke::new(1.1, hue::hex(0x3A352F)));
}

/// The box of a module: its sides, its plate, what is painted on it and its head.
pub fn case(painter: &Painter, d: &Dress, rect: Rect, ear: f32, head: f32, chosen: bool, back: bool) {
    if chosen {
        painter.rect_stroke(rect.expand(1.0), 5.0, Stroke::new(2.0, d.lamp), StrokeKind::Outside);
    }
    // each one is from another piece of wood
    let own = d.kind.bytes().fold(7u32, |h, b| h.wrapping_mul(31) + b as u32) % 211;
    let (left, right) = (rect.with_max_x(rect.left() + ear), rect.with_min_x(rect.right() - ear));
    let ends = [(left, CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }), (right, CornerRadius { ne: 4, se: 4, nw: 0, sw: 0 })];
    for (n, (side, round)) in ends.into_iter().enumerate() {
        let from = vec2(own as f32 + n as f32 * 90.0, own as f32 * 3.0);
        match d.side {
            Side::Walnut => cover(painter, side, round, Skin::Wood, hue::hex(0x9A5F38), from, 1.0),
            Side::Rosewood => cover(painter, side, round, Skin::Wood, hue::hex(0x7A2F1F), from, 0.8),
            Side::Oak => cover(painter, side, round, Skin::Wood, hue::hex(0xE0B47A), from, 1.0),
            Side::Ivory => cover(painter, side, round, Skin::Rough, hue::hex(0xEDE2CB), from, 1.0),
            Side::Steel => cover(painter, side, round, Skin::Brushed, hue::hex(0x8E9296), from, 1.0),
            Side::Hide => cover(painter, side, round, Skin::Rough, hue::hex(0x332C28), from, 3.0),
            Side::Paint => cover(painter, side, round, Skin::Rough, look::mix(d.trim, hue::hex(0x101010), 0.18), from, 1.0),
        }
        // round towards the outside, and in the shadow of the plate
        let (out, inn) = if n == 0 { (side.left(), side.right()) } else { (side.right(), side.left()) };
        painter.vline(out + if n == 0 { 1.0 } else { -1.0 }, side.y_range().shrink(3.0), Stroke::new(1.0, Color32::from_white_alpha(34)));
        painter.vline(inn + if n == 0 { -0.5 } else { 0.5 }, side.y_range(), Stroke::new(1.5, Color32::from_black_alpha(110)));
        let holes = if rect.height() < 50.0 { vec![rect.center().y] } else { vec![rect.top() + 14.0, rect.bottom() - 14.0] };
        for (i, y) in holes.into_iter().enumerate() {
            screw(painter, pos2(side.center().x, y), (own as usize + n * 5 + i * 11) as f32);
        }
    }
    let plate = rect.shrink2(vec2(ear, 0.0));
    let color = if back { d.behind() } else { d.plate };
    let from = vec2(own as f32, own as f32);
    // light plates that are nearly grey are of bare metal
    let grey = color.r().max(color.g()).max(color.b()) - color.r().min(color.g()).min(color.b()) < 26 && color.g() > 120;
    cover(painter, plate, 0.0, if grey { Skin::Brushed } else { Skin::Rough }, color, from, 1.0);
    let (top, face) = plate.split_top_bottom_at_y(plate.top() + head);
    if face.height() > 4.0 && !back {
        paint(&painter.with_clip_rect(face.intersect(painter.clip_rect())), d, face);
    }
    fade(painter, plate, Color32::from_white_alpha(10), Color32::from_black_alpha(34));
    match d.top {
        _ if back => {}
        Top::Metal => metal(painter, top, 0.0),
        Top::Band => cover(painter, top, 0.0, Skin::Rough, d.trim, from, 1.0),
        Top::Lines if face.height() > 4.0 => {
            for (i, k) in [0.0, 0.35, 0.65].into_iter().enumerate() {
                painter.hline(plate.x_range(), top.bottom() - 1.0 - i as f32 * 2.5, Stroke::new(1.5, look::mix(d.trim, d.plate, k)));
            }
        }
        _ => {}
    }
    painter.hline(plate.x_range(), plate.top() + 0.5, Stroke::new(1.0, Color32::from_white_alpha(46)));
    painter.hline(plate.x_range(), plate.bottom() - 0.5, Stroke::new(1.0, Color32::from_black_alpha(120)));
    if face.height() > 4.0 {
        painter.hline(plate.x_range(), top.bottom(), Stroke::new(1.0, Color32::from_black_alpha(90)));
    }
}

/// What is painted on a plate. It is faint: over it there are words.
fn paint(painter: &Painter, d: &Dress, face: Rect) {
    let color = look::mix(d.plate, d.trim, if matches!(d.art, Art::Peaks | Art::Waves) { 0.1 } else { 0.15 });
    let pen = Stroke::new(1.0, color);
    let corner = face.right_bottom();
    match d.art {
        Art::None => {}
        Art::Stripes => {
            for i in 0..4 {
                let x = corner.x - 70.0 - i as f32 * 34.0;
                let lean = face.height() * 0.6;
                painter.line_segment([pos2(x + lean, face.top() - 10.0), pos2(x - 10.0, face.bottom() + 10.0)], Stroke::new(16.0 - i as f32 * 3.5, color));
            }
        }
        Art::Sun => {
            for i in 0..=24 {
                let a = (0.5 + i as f32 / 48.0) * TAU;
                painter.line_segment([corner + Vec2::angled(a) * 46.0, corner + Vec2::angled(a) * 900.0], Stroke::new(if i % 2 == 0 { 5.0 } else { 1.5 }, color));
            }
        }
        Art::Rings => (1..=14).for_each(|i| _ = painter.circle_stroke(corner + vec2(-90.0, 0.0), i as f32 * 30.0, Stroke::new(2.0, color))),
        Art::Waves => {
            for row in 0..(face.height() / 26.0) as usize + 2 {
                let y = face.top() + row as f32 * 26.0;
                let points = (0..=(face.width() / 12.0) as usize + 1).map(|i| pos2(face.left() + i as f32 * 12.0, y + (i as f32 * 0.4 + row as f32 * 0.7).sin() * 8.0)).collect();
                painter.add(Shape::line(points, Stroke::new(1.6, color)));
            }
        }
        Art::Grid => {
            (1..(face.width() / 24.0) as usize + 1).for_each(|i| _ = painter.vline(face.left() + i as f32 * 24.0, face.y_range(), pen));
            (1..(face.height() / 24.0) as usize + 1).for_each(|i| _ = painter.hline(face.x_range(), face.top() + i as f32 * 24.0, pen));
        }
        Art::Dots => {
            for row in 0..((face.height() / 18.0) as usize + 1).min(40) {
                for i in 0..(face.width() / 36.0) as usize + 1 {
                    painter.circle_filled(pos2(face.left() + i as f32 * 36.0 + (row % 2) as f32 * 18.0, face.top() + 9.0 + row as f32 * 18.0), 2.6, color);
                }
            }
        }
        Art::Pins => (1..(face.width() / 9.0) as usize + 1).for_each(|i| _ = painter.vline(face.left() + i as f32 * 9.0, face.y_range(), pen)),
        Art::Peaks => {
            for row in 0..(face.height() / 30.0) as usize + 2 {
                let y = face.top() + row as f32 * 30.0;
                let points = (0..=(face.width() / 40.0) as usize + 1).map(|i| pos2(face.left() + i as f32 * 40.0, y - (i % 2) as f32 * 22.0)).collect();
                painter.add(Shape::line(points, Stroke::new(3.0, color)));
            }
        }
    }
}

/// Its name as its maker would write it, in the space that is left in the head.
pub fn title(painter: &Painter, d: &Dress, room: Rect, name: &str) -> bool {
    let color = printed(d.top());
    let (text, font, slanted, apart) = match d.letter {
        Letter::Wide => (name.to_uppercase(), look::strong(12.0), false, 4.0),
        Letter::Small => (name.to_lowercase(), look::strong(16.0), false, 0.0),
        Letter::Machine => (name.to_uppercase(), FontId::monospace(12.5), false, 1.5),
        Letter::Slanted => (name.into(), look::strong(16.0), true, 0.2),
        Letter::Heavy => (name.to_uppercase(), look::strong(15.0), false, 0.6),
    };
    let format = TextFormat { font_id: font, color, italics: slanted, extra_letter_spacing: apart, ..Default::default() };
    let words = painter.layout_job(epaint::text::LayoutJob::single_section(text, format));
    let size = words.size();
    let fits = size.x <= room.width();
    if fits {
        painter.galley(pos2(room.right() - size.x, room.center().y - size.y / 2.0), words, color);
    }
    fits
}

/// The frame of a group of knobs, with its name printed on it.
pub fn frame(painter: &Painter, d: &Dress, rect: Rect, name: &str, left: bool) {
    let ink = printed(d.plate);
    let soft = look::mix(d.plate, ink, 0.42);
    let words = painter.layout_no_wrap(name.to_uppercase(), look::strong(9.5), look::mix(d.plate, ink, 0.88));
    let long = words.size().x;
    let light = ink.r() < 100;
    let x = if left || matches!(d.frame, Frame::Rule | Frame::Corners) { rect.left() + 9.0 } else { rect.center().x - long / 2.0 };
    let pen = Stroke::new(1.0, soft);
    match d.frame {
        Frame::Well => {
            painter.rect_filled(rect, 5.0, Color32::from_black_alpha(if light { 20 } else { 64 }));
            painter.hline(rect.x_range().shrink(4.0), rect.bottom(), Stroke::new(1.0, Color32::from_white_alpha(if light { 90 } else { 22 })));
        }
        Frame::Line => {
            // the line stops where the name is
            let all = rect.with_min_y(rect.top() + 7.0);
            let clip = painter.clip_rect();
            for part in [all.expand(2.0).with_max_x(x - 4.0), all.expand(2.0).with_min_x(x + long + 4.0), Rect::from_x_y_ranges(x - 4.0..=x + long + 4.0, all.top() + 9.0..=all.bottom() + 2.0)] {
                painter.with_clip_rect(part.intersect(clip)).rect_stroke(all, 5.0, pen, StrokeKind::Inside);
            }
        }
        Frame::Rule => {
            painter.hline(x + long + 6.0..=rect.right() - 4.0, rect.top() + 8.0, pen);
            painter.hline(rect.left()..=x - 3.0, rect.top() + 8.0, Stroke::new(3.0, if hue::apart(d.trim, d.plate) > 110.0 { d.trim } else { soft }));
        }
        Frame::Corners => {
            let r = rect.shrink(0.5);
            for (corner, sx, sy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
                painter.add(Shape::line(vec![corner + vec2(sx * 9.0, 0.0), corner, corner + vec2(0.0, sy * 9.0)], Stroke::new(1.5, soft)));
            }
        }
    }
    painter.with_clip_rect(rect.intersect(painter.clip_rect())).galley(pos2(x, rect.top() + 1.5), words, ink);
}

/// Metal that was turned: it shines in the same directions, whatever its knob does.
pub fn turned(painter: &Painter, center: Pos2, radius: f32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, hue::hex(0xCFC9BD));
    const N: u32 = 32;
    for i in 0..=N {
        let a = i as f32 / N as f32 * TAU;
        let k = 0.5 + 0.34 * (2.0 * a + 0.9).cos() + 0.16 * (4.0 * a).sin();
        mesh.colored_vertex(center + Vec2::angled(a) * radius, look::mix(hue::hex(0x7C776D), hue::hex(0xFBF7EE), k));
    }
    (1..=N).for_each(|i| mesh.add_triangle(0, i, i + 1));
    painter.add(mesh);
    painter.circle_stroke(center, radius, Stroke::new(1.0, hue::hex(0x5E594F)));
}

/// A knob, turned to `at` from 0 to 1. Its marks are strong from `zero` to where it is.
/// Those that are not in a module have the cap that they say.
pub fn knob(painter: &Painter, center: Pos2, k: f32, at: f32, zero: f32, hot: bool, cap: Option<Color32>) {
    let d = hue::dress();
    let back = d.map_or(hue::case(), |d| d.plate);
    let ink = printed(back);
    let way = |at: f32| Vec2::angled((0.75 + 1.5 * at) * std::f32::consts::PI);
    let (low, high) = (zero.min(at) - 0.01, zero.max(at) + 0.01);
    let marks = d.map_or(Marks::Ticks, |d| d.marks);
    let tone = |t: f32| if t >= low && t <= high { ink } else { look::mix(back, ink, 0.34) };
    match marks {
        Marks::Ticks => (0..=20).for_each(|i| {
            let t = i as f32 / 20.0;
            let long = if i % 5 == 0 { 17.6 } else { 16.4 };
            painter.line_segment([center + way(t) * 13.8 * k, center + way(t) * long * k], Stroke::new(1.1 * k, tone(t)));
        }),
        Marks::Dots => (0..=10).for_each(|i| _ = painter.circle_filled(center + way(i as f32 / 10.0) * 15.6 * k, 1.15 * k, tone(i as f32 / 10.0))),
        Marks::Arc => {
            let arc = |a: f32, b: f32| (0..=28).map(|i| center + way(a + (b - a) * i as f32 / 28.0) * 15.4 * k).collect::<Vec<_>>();
            painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(1.0 * k, look::mix(back, ink, 0.34))));
            if high - low > 0.03 {
                painter.add(Shape::line(arc(zero, at), Stroke::new(2.4 * k, ink)));
            }
        }
    }
    let black = if hot { hue::hex(0x3A332D) } else { hue::hex(0x1D1916) };
    let (white, dark) = (hue::hex(0xFFF8EA), hue::hex(0x1A1512));
    let line = |from: f32, to: f32, wide: f32, color: Color32| _ = painter.line_segment([center + way(at) * from * k, center + way(at) * to * k], Stroke::new(wide * k, color));
    let shine = |radius: f32| _ = painter.circle_stroke(center + vec2(0.0, 0.5) * k, radius * k, Stroke::new(0.8 * k, Color32::from_white_alpha(if hot { 90 } else { 44 })));
    painter.circle_filled(center + vec2(0.0, 2.2) * k, 12.0 * k, Color32::from_black_alpha(90));
    let which = match (d, cap) {
        (_, Some(_)) => Knob::Cap,
        (Some(d), None) => d.knob,
        (None, None) => Knob::Bakelite,
    };
    let fluted = |radius: f32| {
        (0..14).for_each(|i| _ = painter.circle_filled(center + Vec2::angled(i as f32 / 14.0 * TAU + at * 4.7) * (radius - 1.0) * k, 1.8 * k, black));
        painter.circle_filled(center, (radius - 0.4) * k, black);
    };
    match which {
        Knob::Bakelite => {
            fluted(11.4);
            shine(7.8);
            line(3.0, 11.6, 2.0, white);
        }
        Knob::Spun => {
            painter.circle_filled(center, 12.0 * k, black);
            turned(painter, center, 10.4 * k);
            line(3.5, 10.4, 2.2, dark);
        }
        Knob::Beak => {
            painter.circle_filled(center, 8.6 * k, black);
            let (f, s) = (way(at) * k, way(at).rot90() * k);
            painter.add(Shape::convex_polygon(vec![center + f * 13.0 + s * 1.2, center + f * 13.0 - s * 1.2, center - s * 5.6, center - f * 9.0 - s * 3.4, center - f * 9.0 + s * 3.4, center + s * 5.6], if hot { hue::hex(0x4A423A) } else { hue::hex(0x2A2521) }, Stroke::new(0.8 * k, Color32::from_white_alpha(50))));
            line(-7.0, 12.4, 1.5, white);
        }
        Knob::Skirt => {
            turned(painter, center, 12.2 * k);
            line(7.6, 12.0, 2.0, dark);
            painter.circle_filled(center, 7.8 * k, black);
            shine(6.4);
            line(2.0, 7.2, 1.6, white);
        }
        Knob::Cream => {
            painter.circle_filled(center, 11.8 * k, hue::hex(0x9C8D70));
            painter.circle_filled(center - vec2(0.0, 0.6) * k, 11.0 * k, hue::hex(if hot { 0xFFF8E6 } else { 0xEFE4CA }));
            painter.circle_stroke(center - vec2(0.0, 0.6) * k, 7.6 * k, Stroke::new(0.9 * k, hue::hex(0xCDBE9E)));
            line(3.0, 10.8, 2.2, dark);
        }
        Knob::Cap => {
            fluted(11.6);
            let own = cap.or(d.map(|d| d.trim)).unwrap_or(black);
            painter.circle(center, 7.6 * k, if hot { look::mix(own, white, 0.2) } else { own }, Stroke::new(0.8 * k, Color32::from_white_alpha(60)));
            line(7.4, 11.8, 2.0, white);
            line(2.0, 7.0, 1.6, printed(own));
        }
        Knob::Dome => {
            painter.circle_filled(center, 10.4 * k, black);
            painter.circle_filled(center - vec2(2.2, 3.0) * k, 4.2 * k, Color32::from_white_alpha(if hot { 50 } else { 26 }));
            shine(9.8);
            painter.circle_filled(center + way(at) * 7.2 * k, 1.7 * k, white);
        }
    }
}

/// Where a needle is for a level, from 0 to 1: as in real ones, that follow the volts.
fn swing(level: f32) -> f32 {
    (level / 1.413).clamp(0.0, 1.0)
}

/// The needle takes its time: some 0.3 s to arrive.
fn needle(ui: &Ui, key: Id, level: f32) -> f32 {
    let before = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(0.0);
    let dt = ui.input(|i| i.stable_dt.min(0.1));
    let to = swing(level);
    let now = before + (to - before) * (1.0 - (-dt / 0.09).exp());
    let now = if (to - now).abs() < 0.002 { to } else { now };
    ui.data_mut(|d| d.insert_temp(key, now));
    if now != to {
        ui.ctx().request_repaint();
    }
    now
}

const PAPER: u32 = 0xF6E2B2;

/// A long window with paper behind, a bulb, and a needle that goes along it.
pub fn along(ui: &Ui, rect: Rect, key: Id, level: f32) {
    let painter = ui.painter();
    let lit = level > 0.001;
    let paper = look::mix(hue::hex(0x8A7850), hue::hex(PAPER), if lit { 1.0 } else { 0.72 });
    painter.rect(rect, 2.0, paper, Stroke::new(1.5, hue::hex(0x1C1815)), StrokeKind::Outside);
    fade(painter, rect, Color32::from_black_alpha(46), Color32::TRANSPARENT);
    let inside = rect.shrink2(vec2(5.0, 0.0));
    let x = |k: f32| inside.left() + k * inside.width();
    painter.rect_filled(Rect::from_x_y_ranges(x(swing(1.0))..=x(1.0), rect.bottom() - 4.0..=rect.bottom() - 1.0), 0.0, hue::hex(0xC03A28));
    for db in [-20.0f32, -12.0, -9.0, -6.0, -3.0, 0.0, 3.0] {
        painter.vline(x(swing(10f32.powf(db / 20.0))), rect.bottom() - 7.0..=rect.bottom() - 1.0, Stroke::new(1.0, hue::hex(if db >= 0.0 { 0x9A2A1C } else { 0x3A2E1E })));
    }
    let at = x(needle(ui, key, level));
    painter.vline(at, rect.y_range(), Stroke::new(1.6, hue::hex(0x1A1512)));
}

/// The meter of the master, with its needle.
pub fn dial(ui: &Ui, rect: Rect, key: Id, level: f32) {
    metal(ui.painter(), rect, 4.0);
    let glass = rect.shrink(4.0);
    let painter = ui.painter().with_clip_rect(glass.intersect(ui.clip_rect()));
    painter.rect_filled(glass, 3.0, hue::hex(PAPER));
    let far = glass.height() * 1.25;
    let hinge = pos2(glass.center().x, glass.bottom() + far * 0.42);
    let wide = (glass.width() * 0.37 / far).clamp(0.2, 1.0).asin();
    let way = |k: f32| vec2((wide * (2.0 * k - 1.0)).sin(), -(wide * (2.0 * k - 1.0)).cos());
    let red = swing(1.0);
    let arc = |a: f32, b: f32| (0..=20).map(|i| hinge + way(a + (b - a) * i as f32 / 20.0) * far).collect::<Vec<_>>();
    painter.add(Shape::line(arc(0.0, red), Stroke::new(1.2, hue::hex(0x2A2018))));
    painter.add(Shape::line(arc(red, 1.0), Stroke::new(3.0, hue::hex(0xC03A28))));
    for (db, name) in [(-20.0f32, "20"), (-10.0, "10"), (-6.0, "6"), (-3.0, "3"), (0.0, "0"), (3.0, "3")] {
        let (k, color) = (swing(10f32.powf(db / 20.0)), hue::hex(if db >= 0.0 { 0xA02C1D } else { 0x2A2018 }));
        painter.line_segment([hinge + way(k) * far, hinge + way(k) * (far + 4.0)], Stroke::new(1.1, color));
        painter.text(hinge + way(k) * (far + 9.0), Align2::CENTER_CENTER, name, FontId::proportional(8.5), color);
    }
    painter.text(pos2(glass.center().x, glass.bottom() - 9.0), Align2::CENTER_CENTER, "dB", look::strong(9.0), hue::hex(0x2A2018));
    painter.line_segment([hinge, hinge + way(needle(ui, key, level)) * (far + 2.0)], Stroke::new(1.4, hue::hex(0x1A1512)));
    painter.rect_stroke(glass, 3.0, Stroke::new(1.5, hue::hex(0x1C1815)), StrokeKind::Inside);
    fade(&painter, glass, Color32::from_black_alpha(40), Color32::TRANSPARENT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hue::{apart, contrast};
    use prodigee_core::catalog::CATALOG;

    #[test]
    fn each_module_has_its_own() {
        for spec in CATALOG {
            assert_eq!(ALL.iter().filter(|d| d.kind == spec.kind).count(), 1, "{}", spec.kind);
        }
        assert_eq!(ALL.len(), CATALOG.len(), "one is for nobody");
    }

    #[test]
    fn no_two_are_alike() {
        let mut wrong = Vec::new();
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[i + 1..] {
                assert_ne!(a.sign, b.sign, "{} and {}", a.kind, b.kind);
                // how much is seen from far: the plate and the head first, then what is on them
                let plate = (apart(a.plate, b.plate) / 40.0).min(4.0);
                let head = (apart(a.top(), b.top()) / 60.0).min(2.0);
                let rest = [a.side != b.side, a.knob != b.knob, a.marks != b.marks, a.art != b.art, a.frame != b.frame, a.letter != b.letter, a.lamp != b.lamp].iter().filter(|x| **x).count() as f32;
                if plate + head + rest * 0.7 < 3.4 {
                    wrong.push(format!("{} and {}: {:.1}", a.kind, b.kind, plate + head + rest * 0.7));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn all_of_them_can_be_read() {
        let mut wrong = Vec::new();
        for d in ALL {
            for (what, back) in [("plate", d.plate), ("head", d.top()), ("back", d.behind())] {
                let ink = printed(back);
                let c = contrast(ink, back);
                // over what is painted, too
                let worst = contrast(look::mix(back, ink, 0.88), if what == "plate" { look::mix(back, d.trim, 0.17) } else { back });
                if c < 5.5 || worst < 4.5 {
                    wrong.push(format!("{} {what}: {c:.1} {worst:.1}", d.kind));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn every_sign_is_well_written() {
        for d in ALL.iter().map(|d| d.sign).chain([PLUG]) {
            for part in d.split(' ') {
                let (how, rest) = part.split_at(1);
                let points: Vec<Vec<f32>> = rest.split('-').map(|p| p.split(',').map(|n| n.parse().unwrap()).collect()).collect();
                let fine = match how { "l" => points.len() > 1 && points.iter().all(|p| p.len() == 2), "c" | "d" => points.len() == 1 && points[0].len() == 3, _ => false };
                assert!(fine && points.iter().flatten().all(|n| (0.0..=16.0).contains(n)), "{d}: {part}");
            }
        }
    }
}

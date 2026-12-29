use super::chords::{climb, inside, scaled};
use super::{Alone, LENGTHS, Later, PLAYS, RATES};
use crate::catalog::{KEYS, PITCH, Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

/// Those with a name, without the custom one.
const NAMED: &[&str] = &["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "harmonic minor", "melodic minor", "spanish", "major pentatonic", "minor pentatonic", "blues", "whole tone", "chromatic"];
pub const PATTERNS: usize = 4;
pub const STEPS: usize = 16;
/// Rows of notes, and what each step has besides them: velocity, length, chance
/// and repeats.
pub const ROWS: usize = 16;
pub const LANES: usize = 4;

crate::params! {
    on: choice("On", "Steps", SWITCH, 1),
    plays: choice("Plays", "Steps", PLAYS, 0),
    pattern: whole("Pattern", "Steps", 1.0, 4.0, 1.0, ""),
    chain: choice("In a row", "Steps", &["1", "2", "4"], 0),
    rate: choice("Step", "Steps", RATES, 4),
    length: whole("Length", "Steps", 1.0, 16.0, 16.0, ""),
    order: choice("Order", "Steps", &["forward", "backward", "there and back", "any"], 0),
    shuffle: lin("Shuffle", "Steps", 0.0, 1.0, 0.0, ""),
    key: choice("Key", "Notes", &KEYS, 0),
    scale: choice("Scale", "Notes", NAMED, 1),
    low: whole("Lowest", "Notes", 12.0, 96.0, 48.0, PITCH),
    gate: lin("Gate", "Notes", 0.05, 1.0, 0.8, ""),
    strum: lin("Strum", "Notes", 0.0, 80.0, 0.0, "ms"),
    a_s1: whole("Notes 1", "Pattern A", 0.0, 65535.0, 21.0, ""),
    a_s2: whole("Notes 2", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s3: whole("Notes 3", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s4: whole("Notes 4", "Pattern A", 0.0, 65535.0, 21.0, ""),
    a_s5: whole("Notes 5", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s6: whole("Notes 6", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s7: whole("Notes 7", "Pattern A", 0.0, 65535.0, 42.0, ""),
    a_s8: whole("Notes 8", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s9: whole("Notes 9", "Pattern A", 0.0, 65535.0, 42.0, ""),
    a_s10: whole("Notes 10", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s11: whole("Notes 11", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s12: whole("Notes 12", "Pattern A", 0.0, 65535.0, 84.0, ""),
    a_s13: whole("Notes 13", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s14: whole("Notes 14", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_s15: whole("Notes 15", "Pattern A", 0.0, 65535.0, 84.0, ""),
    a_s16: whole("Notes 16", "Pattern A", 0.0, 65535.0, 0.0, ""),
    a_v1: lin("Velocity 1", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v2: lin("Velocity 2", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v3: lin("Velocity 3", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v4: lin("Velocity 4", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v5: lin("Velocity 5", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v6: lin("Velocity 6", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v7: lin("Velocity 7", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v8: lin("Velocity 8", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v9: lin("Velocity 9", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v10: lin("Velocity 10", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v11: lin("Velocity 11", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v12: lin("Velocity 12", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v13: lin("Velocity 13", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v14: lin("Velocity 14", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v15: lin("Velocity 15", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_v16: lin("Velocity 16", "Pattern A", 0.0, 1.0, 0.8, ""),
    a_l1: lin("Length 1", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l2: lin("Length 2", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l3: lin("Length 3", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l4: lin("Length 4", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l5: lin("Length 5", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l6: lin("Length 6", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l7: lin("Length 7", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l8: lin("Length 8", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l9: lin("Length 9", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l10: lin("Length 10", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l11: lin("Length 11", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l12: lin("Length 12", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l13: lin("Length 13", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l14: lin("Length 14", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l15: lin("Length 15", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_l16: lin("Length 16", "Pattern A", 0.1, 8.0, 1.0, "steps"),
    a_c1: lin("Chance 1", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c2: lin("Chance 2", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c3: lin("Chance 3", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c4: lin("Chance 4", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c5: lin("Chance 5", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c6: lin("Chance 6", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c7: lin("Chance 7", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c8: lin("Chance 8", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c9: lin("Chance 9", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c10: lin("Chance 10", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c11: lin("Chance 11", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c12: lin("Chance 12", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c13: lin("Chance 13", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c14: lin("Chance 14", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c15: lin("Chance 15", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_c16: lin("Chance 16", "Pattern A", 0.0, 1.0, 1.0, ""),
    a_r1: whole("Repeats 1", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r2: whole("Repeats 2", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r3: whole("Repeats 3", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r4: whole("Repeats 4", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r5: whole("Repeats 5", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r6: whole("Repeats 6", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r7: whole("Repeats 7", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r8: whole("Repeats 8", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r9: whole("Repeats 9", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r10: whole("Repeats 10", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r11: whole("Repeats 11", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r12: whole("Repeats 12", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r13: whole("Repeats 13", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r14: whole("Repeats 14", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r15: whole("Repeats 15", "Pattern A", 1.0, 8.0, 1.0, ""),
    a_r16: whole("Repeats 16", "Pattern A", 1.0, 8.0, 1.0, ""),
    b_s1: whole("Notes 1", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s2: whole("Notes 2", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s3: whole("Notes 3", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s4: whole("Notes 4", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s5: whole("Notes 5", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s6: whole("Notes 6", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s7: whole("Notes 7", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s8: whole("Notes 8", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s9: whole("Notes 9", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s10: whole("Notes 10", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s11: whole("Notes 11", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s12: whole("Notes 12", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s13: whole("Notes 13", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s14: whole("Notes 14", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s15: whole("Notes 15", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_s16: whole("Notes 16", "Pattern B", 0.0, 65535.0, 0.0, ""),
    b_v1: lin("Velocity 1", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v2: lin("Velocity 2", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v3: lin("Velocity 3", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v4: lin("Velocity 4", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v5: lin("Velocity 5", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v6: lin("Velocity 6", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v7: lin("Velocity 7", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v8: lin("Velocity 8", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v9: lin("Velocity 9", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v10: lin("Velocity 10", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v11: lin("Velocity 11", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v12: lin("Velocity 12", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v13: lin("Velocity 13", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v14: lin("Velocity 14", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v15: lin("Velocity 15", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_v16: lin("Velocity 16", "Pattern B", 0.0, 1.0, 0.8, ""),
    b_l1: lin("Length 1", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l2: lin("Length 2", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l3: lin("Length 3", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l4: lin("Length 4", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l5: lin("Length 5", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l6: lin("Length 6", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l7: lin("Length 7", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l8: lin("Length 8", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l9: lin("Length 9", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l10: lin("Length 10", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l11: lin("Length 11", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l12: lin("Length 12", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l13: lin("Length 13", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l14: lin("Length 14", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l15: lin("Length 15", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_l16: lin("Length 16", "Pattern B", 0.1, 8.0, 1.0, "steps"),
    b_c1: lin("Chance 1", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c2: lin("Chance 2", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c3: lin("Chance 3", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c4: lin("Chance 4", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c5: lin("Chance 5", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c6: lin("Chance 6", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c7: lin("Chance 7", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c8: lin("Chance 8", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c9: lin("Chance 9", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c10: lin("Chance 10", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c11: lin("Chance 11", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c12: lin("Chance 12", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c13: lin("Chance 13", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c14: lin("Chance 14", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c15: lin("Chance 15", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_c16: lin("Chance 16", "Pattern B", 0.0, 1.0, 1.0, ""),
    b_r1: whole("Repeats 1", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r2: whole("Repeats 2", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r3: whole("Repeats 3", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r4: whole("Repeats 4", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r5: whole("Repeats 5", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r6: whole("Repeats 6", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r7: whole("Repeats 7", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r8: whole("Repeats 8", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r9: whole("Repeats 9", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r10: whole("Repeats 10", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r11: whole("Repeats 11", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r12: whole("Repeats 12", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r13: whole("Repeats 13", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r14: whole("Repeats 14", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r15: whole("Repeats 15", "Pattern B", 1.0, 8.0, 1.0, ""),
    b_r16: whole("Repeats 16", "Pattern B", 1.0, 8.0, 1.0, ""),
    c_s1: whole("Notes 1", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s2: whole("Notes 2", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s3: whole("Notes 3", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s4: whole("Notes 4", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s5: whole("Notes 5", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s6: whole("Notes 6", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s7: whole("Notes 7", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s8: whole("Notes 8", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s9: whole("Notes 9", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s10: whole("Notes 10", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s11: whole("Notes 11", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s12: whole("Notes 12", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s13: whole("Notes 13", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s14: whole("Notes 14", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s15: whole("Notes 15", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_s16: whole("Notes 16", "Pattern C", 0.0, 65535.0, 0.0, ""),
    c_v1: lin("Velocity 1", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v2: lin("Velocity 2", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v3: lin("Velocity 3", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v4: lin("Velocity 4", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v5: lin("Velocity 5", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v6: lin("Velocity 6", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v7: lin("Velocity 7", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v8: lin("Velocity 8", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v9: lin("Velocity 9", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v10: lin("Velocity 10", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v11: lin("Velocity 11", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v12: lin("Velocity 12", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v13: lin("Velocity 13", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v14: lin("Velocity 14", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v15: lin("Velocity 15", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_v16: lin("Velocity 16", "Pattern C", 0.0, 1.0, 0.8, ""),
    c_l1: lin("Length 1", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l2: lin("Length 2", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l3: lin("Length 3", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l4: lin("Length 4", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l5: lin("Length 5", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l6: lin("Length 6", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l7: lin("Length 7", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l8: lin("Length 8", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l9: lin("Length 9", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l10: lin("Length 10", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l11: lin("Length 11", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l12: lin("Length 12", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l13: lin("Length 13", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l14: lin("Length 14", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l15: lin("Length 15", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_l16: lin("Length 16", "Pattern C", 0.1, 8.0, 1.0, "steps"),
    c_c1: lin("Chance 1", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c2: lin("Chance 2", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c3: lin("Chance 3", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c4: lin("Chance 4", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c5: lin("Chance 5", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c6: lin("Chance 6", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c7: lin("Chance 7", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c8: lin("Chance 8", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c9: lin("Chance 9", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c10: lin("Chance 10", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c11: lin("Chance 11", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c12: lin("Chance 12", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c13: lin("Chance 13", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c14: lin("Chance 14", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c15: lin("Chance 15", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_c16: lin("Chance 16", "Pattern C", 0.0, 1.0, 1.0, ""),
    c_r1: whole("Repeats 1", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r2: whole("Repeats 2", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r3: whole("Repeats 3", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r4: whole("Repeats 4", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r5: whole("Repeats 5", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r6: whole("Repeats 6", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r7: whole("Repeats 7", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r8: whole("Repeats 8", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r9: whole("Repeats 9", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r10: whole("Repeats 10", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r11: whole("Repeats 11", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r12: whole("Repeats 12", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r13: whole("Repeats 13", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r14: whole("Repeats 14", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r15: whole("Repeats 15", "Pattern C", 1.0, 8.0, 1.0, ""),
    c_r16: whole("Repeats 16", "Pattern C", 1.0, 8.0, 1.0, ""),
    d_s1: whole("Notes 1", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s2: whole("Notes 2", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s3: whole("Notes 3", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s4: whole("Notes 4", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s5: whole("Notes 5", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s6: whole("Notes 6", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s7: whole("Notes 7", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s8: whole("Notes 8", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s9: whole("Notes 9", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s10: whole("Notes 10", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s11: whole("Notes 11", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s12: whole("Notes 12", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s13: whole("Notes 13", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s14: whole("Notes 14", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s15: whole("Notes 15", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_s16: whole("Notes 16", "Pattern D", 0.0, 65535.0, 0.0, ""),
    d_v1: lin("Velocity 1", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v2: lin("Velocity 2", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v3: lin("Velocity 3", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v4: lin("Velocity 4", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v5: lin("Velocity 5", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v6: lin("Velocity 6", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v7: lin("Velocity 7", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v8: lin("Velocity 8", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v9: lin("Velocity 9", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v10: lin("Velocity 10", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v11: lin("Velocity 11", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v12: lin("Velocity 12", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v13: lin("Velocity 13", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v14: lin("Velocity 14", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v15: lin("Velocity 15", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_v16: lin("Velocity 16", "Pattern D", 0.0, 1.0, 0.8, ""),
    d_l1: lin("Length 1", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l2: lin("Length 2", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l3: lin("Length 3", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l4: lin("Length 4", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l5: lin("Length 5", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l6: lin("Length 6", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l7: lin("Length 7", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l8: lin("Length 8", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l9: lin("Length 9", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l10: lin("Length 10", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l11: lin("Length 11", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l12: lin("Length 12", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l13: lin("Length 13", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l14: lin("Length 14", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l15: lin("Length 15", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_l16: lin("Length 16", "Pattern D", 0.1, 8.0, 1.0, "steps"),
    d_c1: lin("Chance 1", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c2: lin("Chance 2", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c3: lin("Chance 3", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c4: lin("Chance 4", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c5: lin("Chance 5", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c6: lin("Chance 6", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c7: lin("Chance 7", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c8: lin("Chance 8", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c9: lin("Chance 9", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c10: lin("Chance 10", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c11: lin("Chance 11", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c12: lin("Chance 12", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c13: lin("Chance 13", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c14: lin("Chance 14", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c15: lin("Chance 15", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_c16: lin("Chance 16", "Pattern D", 0.0, 1.0, 1.0, ""),
    d_r1: whole("Repeats 1", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r2: whole("Repeats 2", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r3: whole("Repeats 3", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r4: whole("Repeats 4", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r5: whole("Repeats 5", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r6: whole("Repeats 6", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r7: whole("Repeats 7", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r8: whole("Repeats 8", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r9: whole("Repeats 9", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r10: whole("Repeats 10", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r11: whole("Repeats 11", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r12: whole("Repeats 12", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r13: whole("Repeats 13", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r14: whole("Repeats 14", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r15: whole("Repeats 15", "Pattern D", 1.0, 8.0, 1.0, ""),
    d_r16: whole("Repeats 16", "Pattern D", 1.0, 8.0, 1.0, ""),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Three stairs", group: "Steps", params: "" },
    Preset { name: "Stabs in the fog", group: "Steps", params: "a_s1=85 a_s4=0 a_s7=0 a_s9=0 a_s12=170 a_s15=0 a_l1=3 a_l12=2.5 a_v12=0.6 gate=0.9" },
    Preset { name: "Two hands", group: "Steps", params: "low=36 a_s1=1025 a_s2=0 a_s3=2048 a_s4=0 a_s5=4096 a_s6=0 a_s7=2064 a_s8=0 a_s9=1040 a_s10=0 a_s11=8192 a_s12=0 a_s13=4100 a_s14=0 a_s15=2048 gate=0.6" },
    Preset { name: "Machine gun choir", group: "Steps", params: "a_s1=21 a_s4=0 a_s5=21 a_s7=0 a_s9=42 a_s12=0 a_s13=84 a_s15=0 a_r1=1 a_r5=3 a_r9=1 a_r13=4 a_l1=3 a_l9=3 gate=0.5" },
    Preset { name: "Empty", group: "Steps", params: "a_s1=0 a_s4=0 a_s7=0 a_s9=0 a_s12=0 a_s15=0" },
];

pub static SPEC: Spec = Spec {
    kind: "stacked",
    title: "Stacked Steps",
    about: "Before an instrument: a sequencer whose steps have several notes each. Four patterns, from A to D, of 16 steps; `a_s1` is the sum of the notes of the first step, with 1 for the lowest row, 2 for the next, 4, 8 and so on up to 32768, and the rows go up by the notes of `scale` from `low`. Besides, each step has its velocity (`a_v1`), its length in steps (`a_l1`), its chance (`a_c1`) and how many times it repeats inside of itself (`a_r1`). It plays with the song, or while a key is held, which moves it.",
    color: [54, 74, 50],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[notes("notes")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Stacked(Alone::new())),
};

const FIRST: usize = P::a_s1 as usize;

/// Where a value is among the parameters: lane 0 is the notes, and then the
/// velocities, the lengths, the chances and the repeats.
pub fn place(pattern: usize, lane: usize, step: usize) -> usize {
    FIRST + (pattern * (LANES + 1) + lane) * STEPS + step
}

/// The note of a row.
pub fn row(p: &[f64], row: usize) -> i32 {
    let mask = scaled(p[P::scale as usize] as usize, p[P::key as usize] as u32);
    let low = p[P::low as usize] as i32;
    let first = (low..low + 12).find(|x| inside(mask, *x)).unwrap_or(low);
    climb(mask, first, row)
}

struct Stacked(Alone);

impl Processor for Stacked {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        let rate = LENGTHS[g(P::rate) as usize];
        let length = g(P::length) as i64;
        let all = length << g(P::chain) as i64;
        let one = rate / cx.per_sample;
        self.0.run(cx, g(P::on) > 0.5, g(P::plays) > 0.5, rate, g(P::shuffle), all, out, |now, base, later, out| {
            let step = match g(P::order) as usize {
                0 => now.step.rem_euclid(all),
                1 => all - 1 - now.step.rem_euclid(all),
                2 => {
                    let turn = (2 * all - 2).max(1);
                    let at = now.step.rem_euclid(turn);
                    at.min(turn - at)
                }
                _ => (super::dice([now.step, 63, 2]) * all as f64) as i64,
            };
            let pattern = (g(P::pattern) as i64 - 1 + step / length) as usize % PATTERNS;
            let get = |lane| p[place(pattern, lane, (step % length) as usize)];
            let (notes, vel) = (get(0) as u32, get(1));
            if notes == 0 || vel <= 0.0 || super::dice([now.step, 64, 3]) >= get(3) {
                return;
            }
            let up = now.key.map_or(0, |k| k as i32 - 60);
            let times = get(4) as usize;
            let part = one * get(2) / times as f64;
            for turn in 0..times {
                for (k, r) in (0..ROWS).filter(|r| notes >> r & 1 == 1).enumerate() {
                    if later.room() < 2 {
                        return;
                    }
                    let pitch = row(p, r) + up;
                    let from = now.at as f64 + turn as f64 * part + k as f64 * g(P::strum) / 1000.0 * cx.sr;
                    let vel = vel * (1.0 - 0.08 * turn as f64);
                    if from < now.at as f64 + 1.0 {
                        base.made.on(out, now.at, pitch, vel);
                    } else {
                        later.push(Later { left: from, pitch, vel, key: 0 });
                    }
                    later.push(Later { left: from + (part * g(P::gate)).max(2.0), pitch, vel: 0.0, key: 0 });
                }
            }
        });
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.0.tell(said);
    }
}

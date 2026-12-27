use super::{Alone, LENGTHS, Later, PLAYS, RATES};
use crate::catalog::{PITCH, Place, Preset, Spec, Track, choice, cv, lin, notes, whole};
use crate::engine::{BLOCK, Context, Inputs, NoteEvent, Processor, SAID, Signal};

const SWITCH: &[&str] = &["off", "on"];
pub const STEPS: usize = 16;
pub const PATTERNS: usize = 4;
/// The first of the steps: for each pattern, its notes, velocities, ties and curve.
pub const FIRST: usize = P::a_n1 as usize;
pub const LANES: usize = 4;

crate::params! {
    on: choice("On", "Steps", SWITCH, 1),
    plays: choice("Plays", "Steps", PLAYS, 0),
    pattern: whole("Pattern", "Steps", 1.0, 4.0, 1.0, ""),
    chain: choice("In a row", "Steps", &["1", "2", "4"], 0),
    length: whole("Steps", "Steps", 1.0, 16.0, 16.0, ""),
    rate: choice("Rate", "Steps", RATES, 4),
    shuffle: lin("Shuffle", "Steps", 0.0, 1.0, 0.0, ""),
    order: choice("Order", "Steps", &["forwards", "backwards", "there and back", "random"], 0),
    root: whole("Key", "Notes", 0.0, 127.0, 48.0, PITCH),
    gate: lin("Gate", "Notes", 0.05, 1.0, 0.5, "x"),
    smooth: lin("Smooth", "Curve", 0.0, 1.0, 0.0, ""),
    a_n1: whole("1", "A note", -24.0, 24.0, 0.0, "st"),
    a_n2: whole("2", "A note", -24.0, 24.0, 0.0, "st"),
    a_n3: whole("3", "A note", -24.0, 24.0, 0.0, "st"),
    a_n4: whole("4", "A note", -24.0, 24.0, 0.0, "st"),
    a_n5: whole("5", "A note", -24.0, 24.0, 0.0, "st"),
    a_n6: whole("6", "A note", -24.0, 24.0, 0.0, "st"),
    a_n7: whole("7", "A note", -24.0, 24.0, 0.0, "st"),
    a_n8: whole("8", "A note", -24.0, 24.0, 0.0, "st"),
    a_n9: whole("9", "A note", -24.0, 24.0, 0.0, "st"),
    a_n10: whole("10", "A note", -24.0, 24.0, 0.0, "st"),
    a_n11: whole("11", "A note", -24.0, 24.0, 0.0, "st"),
    a_n12: whole("12", "A note", -24.0, 24.0, 0.0, "st"),
    a_n13: whole("13", "A note", -24.0, 24.0, 0.0, "st"),
    a_n14: whole("14", "A note", -24.0, 24.0, 0.0, "st"),
    a_n15: whole("15", "A note", -24.0, 24.0, 0.0, "st"),
    a_n16: whole("16", "A note", -24.0, 24.0, 0.0, "st"),
    a_v1: lin("1", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v2: lin("2", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v3: lin("3", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v4: lin("4", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v5: lin("5", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v6: lin("6", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v7: lin("7", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v8: lin("8", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v9: lin("9", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v10: lin("10", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v11: lin("11", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v12: lin("12", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v13: lin("13", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v14: lin("14", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v15: lin("15", "A velocity", 0.0, 1.0, 0.8, ""),
    a_v16: lin("16", "A velocity", 0.0, 1.0, 0.8, ""),
    a_t1: choice("1", "A tie", SWITCH, 0),
    a_t2: choice("2", "A tie", SWITCH, 0),
    a_t3: choice("3", "A tie", SWITCH, 0),
    a_t4: choice("4", "A tie", SWITCH, 0),
    a_t5: choice("5", "A tie", SWITCH, 0),
    a_t6: choice("6", "A tie", SWITCH, 0),
    a_t7: choice("7", "A tie", SWITCH, 0),
    a_t8: choice("8", "A tie", SWITCH, 0),
    a_t9: choice("9", "A tie", SWITCH, 0),
    a_t10: choice("10", "A tie", SWITCH, 0),
    a_t11: choice("11", "A tie", SWITCH, 0),
    a_t12: choice("12", "A tie", SWITCH, 0),
    a_t13: choice("13", "A tie", SWITCH, 0),
    a_t14: choice("14", "A tie", SWITCH, 0),
    a_t15: choice("15", "A tie", SWITCH, 0),
    a_t16: choice("16", "A tie", SWITCH, 0),
    a_c1: lin("1", "A curve", 0.0, 1.0, 0.0, ""),
    a_c2: lin("2", "A curve", 0.0, 1.0, 0.0, ""),
    a_c3: lin("3", "A curve", 0.0, 1.0, 0.0, ""),
    a_c4: lin("4", "A curve", 0.0, 1.0, 0.0, ""),
    a_c5: lin("5", "A curve", 0.0, 1.0, 0.0, ""),
    a_c6: lin("6", "A curve", 0.0, 1.0, 0.0, ""),
    a_c7: lin("7", "A curve", 0.0, 1.0, 0.0, ""),
    a_c8: lin("8", "A curve", 0.0, 1.0, 0.0, ""),
    a_c9: lin("9", "A curve", 0.0, 1.0, 0.0, ""),
    a_c10: lin("10", "A curve", 0.0, 1.0, 0.0, ""),
    a_c11: lin("11", "A curve", 0.0, 1.0, 0.0, ""),
    a_c12: lin("12", "A curve", 0.0, 1.0, 0.0, ""),
    a_c13: lin("13", "A curve", 0.0, 1.0, 0.0, ""),
    a_c14: lin("14", "A curve", 0.0, 1.0, 0.0, ""),
    a_c15: lin("15", "A curve", 0.0, 1.0, 0.0, ""),
    a_c16: lin("16", "A curve", 0.0, 1.0, 0.0, ""),
    b_n1: whole("1", "B note", -24.0, 24.0, 0.0, "st"),
    b_n2: whole("2", "B note", -24.0, 24.0, 0.0, "st"),
    b_n3: whole("3", "B note", -24.0, 24.0, 0.0, "st"),
    b_n4: whole("4", "B note", -24.0, 24.0, 0.0, "st"),
    b_n5: whole("5", "B note", -24.0, 24.0, 0.0, "st"),
    b_n6: whole("6", "B note", -24.0, 24.0, 0.0, "st"),
    b_n7: whole("7", "B note", -24.0, 24.0, 0.0, "st"),
    b_n8: whole("8", "B note", -24.0, 24.0, 0.0, "st"),
    b_n9: whole("9", "B note", -24.0, 24.0, 0.0, "st"),
    b_n10: whole("10", "B note", -24.0, 24.0, 0.0, "st"),
    b_n11: whole("11", "B note", -24.0, 24.0, 0.0, "st"),
    b_n12: whole("12", "B note", -24.0, 24.0, 0.0, "st"),
    b_n13: whole("13", "B note", -24.0, 24.0, 0.0, "st"),
    b_n14: whole("14", "B note", -24.0, 24.0, 0.0, "st"),
    b_n15: whole("15", "B note", -24.0, 24.0, 0.0, "st"),
    b_n16: whole("16", "B note", -24.0, 24.0, 0.0, "st"),
    b_v1: lin("1", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v2: lin("2", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v3: lin("3", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v4: lin("4", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v5: lin("5", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v6: lin("6", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v7: lin("7", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v8: lin("8", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v9: lin("9", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v10: lin("10", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v11: lin("11", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v12: lin("12", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v13: lin("13", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v14: lin("14", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v15: lin("15", "B velocity", 0.0, 1.0, 0.0, ""),
    b_v16: lin("16", "B velocity", 0.0, 1.0, 0.0, ""),
    b_t1: choice("1", "B tie", SWITCH, 0),
    b_t2: choice("2", "B tie", SWITCH, 0),
    b_t3: choice("3", "B tie", SWITCH, 0),
    b_t4: choice("4", "B tie", SWITCH, 0),
    b_t5: choice("5", "B tie", SWITCH, 0),
    b_t6: choice("6", "B tie", SWITCH, 0),
    b_t7: choice("7", "B tie", SWITCH, 0),
    b_t8: choice("8", "B tie", SWITCH, 0),
    b_t9: choice("9", "B tie", SWITCH, 0),
    b_t10: choice("10", "B tie", SWITCH, 0),
    b_t11: choice("11", "B tie", SWITCH, 0),
    b_t12: choice("12", "B tie", SWITCH, 0),
    b_t13: choice("13", "B tie", SWITCH, 0),
    b_t14: choice("14", "B tie", SWITCH, 0),
    b_t15: choice("15", "B tie", SWITCH, 0),
    b_t16: choice("16", "B tie", SWITCH, 0),
    b_c1: lin("1", "B curve", 0.0, 1.0, 0.0, ""),
    b_c2: lin("2", "B curve", 0.0, 1.0, 0.0, ""),
    b_c3: lin("3", "B curve", 0.0, 1.0, 0.0, ""),
    b_c4: lin("4", "B curve", 0.0, 1.0, 0.0, ""),
    b_c5: lin("5", "B curve", 0.0, 1.0, 0.0, ""),
    b_c6: lin("6", "B curve", 0.0, 1.0, 0.0, ""),
    b_c7: lin("7", "B curve", 0.0, 1.0, 0.0, ""),
    b_c8: lin("8", "B curve", 0.0, 1.0, 0.0, ""),
    b_c9: lin("9", "B curve", 0.0, 1.0, 0.0, ""),
    b_c10: lin("10", "B curve", 0.0, 1.0, 0.0, ""),
    b_c11: lin("11", "B curve", 0.0, 1.0, 0.0, ""),
    b_c12: lin("12", "B curve", 0.0, 1.0, 0.0, ""),
    b_c13: lin("13", "B curve", 0.0, 1.0, 0.0, ""),
    b_c14: lin("14", "B curve", 0.0, 1.0, 0.0, ""),
    b_c15: lin("15", "B curve", 0.0, 1.0, 0.0, ""),
    b_c16: lin("16", "B curve", 0.0, 1.0, 0.0, ""),
    c_n1: whole("1", "C note", -24.0, 24.0, 0.0, "st"),
    c_n2: whole("2", "C note", -24.0, 24.0, 0.0, "st"),
    c_n3: whole("3", "C note", -24.0, 24.0, 0.0, "st"),
    c_n4: whole("4", "C note", -24.0, 24.0, 0.0, "st"),
    c_n5: whole("5", "C note", -24.0, 24.0, 0.0, "st"),
    c_n6: whole("6", "C note", -24.0, 24.0, 0.0, "st"),
    c_n7: whole("7", "C note", -24.0, 24.0, 0.0, "st"),
    c_n8: whole("8", "C note", -24.0, 24.0, 0.0, "st"),
    c_n9: whole("9", "C note", -24.0, 24.0, 0.0, "st"),
    c_n10: whole("10", "C note", -24.0, 24.0, 0.0, "st"),
    c_n11: whole("11", "C note", -24.0, 24.0, 0.0, "st"),
    c_n12: whole("12", "C note", -24.0, 24.0, 0.0, "st"),
    c_n13: whole("13", "C note", -24.0, 24.0, 0.0, "st"),
    c_n14: whole("14", "C note", -24.0, 24.0, 0.0, "st"),
    c_n15: whole("15", "C note", -24.0, 24.0, 0.0, "st"),
    c_n16: whole("16", "C note", -24.0, 24.0, 0.0, "st"),
    c_v1: lin("1", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v2: lin("2", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v3: lin("3", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v4: lin("4", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v5: lin("5", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v6: lin("6", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v7: lin("7", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v8: lin("8", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v9: lin("9", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v10: lin("10", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v11: lin("11", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v12: lin("12", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v13: lin("13", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v14: lin("14", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v15: lin("15", "C velocity", 0.0, 1.0, 0.0, ""),
    c_v16: lin("16", "C velocity", 0.0, 1.0, 0.0, ""),
    c_t1: choice("1", "C tie", SWITCH, 0),
    c_t2: choice("2", "C tie", SWITCH, 0),
    c_t3: choice("3", "C tie", SWITCH, 0),
    c_t4: choice("4", "C tie", SWITCH, 0),
    c_t5: choice("5", "C tie", SWITCH, 0),
    c_t6: choice("6", "C tie", SWITCH, 0),
    c_t7: choice("7", "C tie", SWITCH, 0),
    c_t8: choice("8", "C tie", SWITCH, 0),
    c_t9: choice("9", "C tie", SWITCH, 0),
    c_t10: choice("10", "C tie", SWITCH, 0),
    c_t11: choice("11", "C tie", SWITCH, 0),
    c_t12: choice("12", "C tie", SWITCH, 0),
    c_t13: choice("13", "C tie", SWITCH, 0),
    c_t14: choice("14", "C tie", SWITCH, 0),
    c_t15: choice("15", "C tie", SWITCH, 0),
    c_t16: choice("16", "C tie", SWITCH, 0),
    c_c1: lin("1", "C curve", 0.0, 1.0, 0.0, ""),
    c_c2: lin("2", "C curve", 0.0, 1.0, 0.0, ""),
    c_c3: lin("3", "C curve", 0.0, 1.0, 0.0, ""),
    c_c4: lin("4", "C curve", 0.0, 1.0, 0.0, ""),
    c_c5: lin("5", "C curve", 0.0, 1.0, 0.0, ""),
    c_c6: lin("6", "C curve", 0.0, 1.0, 0.0, ""),
    c_c7: lin("7", "C curve", 0.0, 1.0, 0.0, ""),
    c_c8: lin("8", "C curve", 0.0, 1.0, 0.0, ""),
    c_c9: lin("9", "C curve", 0.0, 1.0, 0.0, ""),
    c_c10: lin("10", "C curve", 0.0, 1.0, 0.0, ""),
    c_c11: lin("11", "C curve", 0.0, 1.0, 0.0, ""),
    c_c12: lin("12", "C curve", 0.0, 1.0, 0.0, ""),
    c_c13: lin("13", "C curve", 0.0, 1.0, 0.0, ""),
    c_c14: lin("14", "C curve", 0.0, 1.0, 0.0, ""),
    c_c15: lin("15", "C curve", 0.0, 1.0, 0.0, ""),
    c_c16: lin("16", "C curve", 0.0, 1.0, 0.0, ""),
    d_n1: whole("1", "D note", -24.0, 24.0, 0.0, "st"),
    d_n2: whole("2", "D note", -24.0, 24.0, 0.0, "st"),
    d_n3: whole("3", "D note", -24.0, 24.0, 0.0, "st"),
    d_n4: whole("4", "D note", -24.0, 24.0, 0.0, "st"),
    d_n5: whole("5", "D note", -24.0, 24.0, 0.0, "st"),
    d_n6: whole("6", "D note", -24.0, 24.0, 0.0, "st"),
    d_n7: whole("7", "D note", -24.0, 24.0, 0.0, "st"),
    d_n8: whole("8", "D note", -24.0, 24.0, 0.0, "st"),
    d_n9: whole("9", "D note", -24.0, 24.0, 0.0, "st"),
    d_n10: whole("10", "D note", -24.0, 24.0, 0.0, "st"),
    d_n11: whole("11", "D note", -24.0, 24.0, 0.0, "st"),
    d_n12: whole("12", "D note", -24.0, 24.0, 0.0, "st"),
    d_n13: whole("13", "D note", -24.0, 24.0, 0.0, "st"),
    d_n14: whole("14", "D note", -24.0, 24.0, 0.0, "st"),
    d_n15: whole("15", "D note", -24.0, 24.0, 0.0, "st"),
    d_n16: whole("16", "D note", -24.0, 24.0, 0.0, "st"),
    d_v1: lin("1", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v2: lin("2", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v3: lin("3", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v4: lin("4", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v5: lin("5", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v6: lin("6", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v7: lin("7", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v8: lin("8", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v9: lin("9", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v10: lin("10", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v11: lin("11", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v12: lin("12", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v13: lin("13", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v14: lin("14", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v15: lin("15", "D velocity", 0.0, 1.0, 0.0, ""),
    d_v16: lin("16", "D velocity", 0.0, 1.0, 0.0, ""),
    d_t1: choice("1", "D tie", SWITCH, 0),
    d_t2: choice("2", "D tie", SWITCH, 0),
    d_t3: choice("3", "D tie", SWITCH, 0),
    d_t4: choice("4", "D tie", SWITCH, 0),
    d_t5: choice("5", "D tie", SWITCH, 0),
    d_t6: choice("6", "D tie", SWITCH, 0),
    d_t7: choice("7", "D tie", SWITCH, 0),
    d_t8: choice("8", "D tie", SWITCH, 0),
    d_t9: choice("9", "D tie", SWITCH, 0),
    d_t10: choice("10", "D tie", SWITCH, 0),
    d_t11: choice("11", "D tie", SWITCH, 0),
    d_t12: choice("12", "D tie", SWITCH, 0),
    d_t13: choice("13", "D tie", SWITCH, 0),
    d_t14: choice("14", "D tie", SWITCH, 0),
    d_t15: choice("15", "D tie", SWITCH, 0),
    d_t16: choice("16", "D tie", SWITCH, 0),
    d_c1: lin("1", "D curve", 0.0, 1.0, 0.0, ""),
    d_c2: lin("2", "D curve", 0.0, 1.0, 0.0, ""),
    d_c3: lin("3", "D curve", 0.0, 1.0, 0.0, ""),
    d_c4: lin("4", "D curve", 0.0, 1.0, 0.0, ""),
    d_c5: lin("5", "D curve", 0.0, 1.0, 0.0, ""),
    d_c6: lin("6", "D curve", 0.0, 1.0, 0.0, ""),
    d_c7: lin("7", "D curve", 0.0, 1.0, 0.0, ""),
    d_c8: lin("8", "D curve", 0.0, 1.0, 0.0, ""),
    d_c9: lin("9", "D curve", 0.0, 1.0, 0.0, ""),
    d_c10: lin("10", "D curve", 0.0, 1.0, 0.0, ""),
    d_c11: lin("11", "D curve", 0.0, 1.0, 0.0, ""),
    d_c12: lin("12", "D curve", 0.0, 1.0, 0.0, ""),
    d_c13: lin("13", "D curve", 0.0, 1.0, 0.0, ""),
    d_c14: lin("14", "D curve", 0.0, 1.0, 0.0, ""),
    d_c15: lin("15", "D curve", 0.0, 1.0, 0.0, ""),
    d_c16: lin("16", "D curve", 0.0, 1.0, 0.0, ""),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Acid one", group: "Basses", params: "root=36 a_n3=12 a_n5=3 a_n8=10 a_n10=12 a_n13=-2 a_n15=3 a_n16=5 a_v1=1 a_v2=0.6 a_v3=0.8 a_v4=0 a_v5=0.9 a_v6=0.6 a_v7=0 a_v8=0.8 a_v9=1 a_v10=0.7 a_v11=0.6 a_v12=0 a_v13=0.9 a_v14=0.6 a_v15=0.8 a_v16=0.7 a_t2=on a_t3=on a_t8=on a_t11=on a_t15=on a_c1=0.2 a_c2=0.1 a_c3=0.6 a_c4=0.1 a_c5=0.4 a_c8=0.8 a_c9=0.3 a_c10=0.7 a_c11=0.1 a_c13=0.5 a_c14=0.2 a_c15=0.6 a_c16=0.9" },
    Preset { name: "Off beat", group: "Basses", params: "root=36 gate=0.7 a_v1=0 a_v2=0 a_v3=0.9 a_v4=0 a_v5=0 a_v6=0 a_v7=0.9 a_v8=0 a_v9=0 a_v10=0 a_v11=0.9 a_v12=0 a_v13=0 a_v14=0 a_v15=0.9 a_v16=0" },
    Preset { name: "Octaves", group: "Basses", params: "root=36 gate=0.4 a_n3=12 a_n7=12 a_n11=12 a_n15=12 a_n16=10 a_v1=1 a_v2=0 a_v3=0.8 a_v4=0 a_v5=0.9 a_v6=0 a_v7=0.8 a_v8=0 a_v9=1 a_v10=0 a_v11=0.8 a_v12=0 a_v13=0.9 a_v14=0 a_v15=0.8 a_v16=0" },
    Preset { name: "Minor run", group: "Lines", params: "root=60 a_n2=3 a_n3=7 a_n4=10 a_n5=12 a_n6=10 a_n7=7 a_n8=3 a_n10=3 a_n11=7 a_n12=10 a_n13=15 a_n14=12 a_n15=10 a_n16=7 a_v1=1 a_v2=0.6 a_v3=0.7 a_v4=0.6 a_v5=0.9 a_v6=0.6 a_v7=0.7 a_v8=0.6 a_v9=1 a_v10=0.6 a_v11=0.7 a_v12=0.6 a_v13=0.9 a_v14=0.6 a_v15=0.7 a_v16=0.6" },
    Preset { name: "Slow waves", group: "Curves", params: "rate=1/8 smooth=0.6 gate=1 a_v1=0.8 a_v2=0.8 a_v3=0.8 a_v4=0.8 a_v5=0.8 a_v6=0.8 a_v7=0.8 a_v8=0.8 a_v9=0.8 a_v10=0.8 a_v11=0.8 a_v12=0.8 a_v13=0.8 a_v14=0.8 a_v15=0.8 a_v16=0.8 a_t1=on a_t2=on a_t3=on a_t4=on a_t5=on a_t6=on a_t7=on a_t8=on a_t9=on a_t10=on a_t11=on a_t12=on a_t13=on a_t14=on a_t15=on a_c2=0.2 a_c3=0.45 a_c4=0.7 a_c5=0.9 a_c6=1 a_c7=0.9 a_c8=0.7 a_c9=0.45 a_c10=0.2 a_c12=0.3 a_c13=0.7 a_c14=1 a_c15=0.5 a_c16=0.15" },
    Preset { name: "Only the curve", group: "Curves", params: "a_v1=0 a_v2=0 a_v3=0 a_v4=0 a_v5=0 a_v6=0 a_v7=0 a_v8=0 a_v9=0 a_v10=0 a_v11=0 a_v12=0 a_v13=0 a_v14=0 a_v15=0 a_v16=0 a_c1=1 a_c3=0.5 a_c5=0.8 a_c7=0.3 a_c9=1 a_c11=0.6 a_c12=0.2 a_c13=0.8 a_c14=0.1 a_c15=0.4" },
];

pub static SPEC: Spec = Spec {
    kind: "steps",
    title: "Step Sequencer",
    about: "Before an instrument: plays by itself a line of up to 16 steps while the song plays, or, with `plays` held, in the key that is pressed. Four patterns, A to D, that `pattern` chooses (automate it) and `chain` puts in a row. In the pattern A, `a_n1`…`a_n16` are the semitones of each step from `root` (from the held key, if it plays by keys), `a_v1`… the velocities, where 0 is a rest, and `a_t1`… tie a step with the next one: with the same note it is only one longer, with another it slides if the instrument plays legato. `a_c1`… is a curve apart, that comes out of `curve`, from 0 to 1, to move any other thing with the steps: steps.curve -> bass.cutoff_cv. Connect steps.notes -> instrument.notes.",
    color: [54, 74, 58],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[notes("notes"), cv("curve")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Steps { alone: Alone::new(), curve: 0.0, at: 0.0, tied: None }),
};

/// Where a value is among the parameters: lane 0 is the notes, 1 the velocities,
/// 2 the ties and 3 the curve.
pub fn place(pattern: usize, lane: usize, step: usize) -> usize {
    FIRST + (pattern * LANES + lane) * STEPS + step
}

struct Steps {
    alone: Alone,
    /// Where the curve goes and where it is.
    curve: f64,
    at: f64,
    /// The note that goes on in the next step.
    tied: Option<i32>,
}

impl Processor for Steps {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        let rate = LENGTHS[g(P::rate) as usize];
        let length = g(P::length) as i64;
        let row = 1i64 << g(P::chain) as i64;
        let all = length * row;
        let (curve, tied) = (&mut self.curve, &mut self.tied);
        self.alone.run(cx, g(P::on) > 0.5, g(P::plays) > 0.5, rate, g(P::shuffle), all, out, |now, base, later, out| {
            let step = match g(P::order) as usize {
                0 => now.step.rem_euclid(all),
                1 => all - 1 - now.step.rem_euclid(all),
                2 => {
                    let turn = (2 * all - 2).max(1);
                    let at = now.step.rem_euclid(turn);
                    at.min(turn - at)
                }
                _ => (super::dice([now.step, 31, 5]) * all as f64) as i64,
            };
            let pattern = (g(P::pattern) as i64 - 1 + step / length) as usize % PATTERNS;
            let get = |lane| p[place(pattern, lane, (step % length) as usize)];
            *curve = get(3);
            let pitch = now.key.map_or(g(P::root) as i32, |k| k as i32) + get(0) as i32;
            let vel = get(1);
            let before = tied.take();
            if vel <= 0.0 || later.room() == 0 {
                return;
            }
            let whole = rate / cx.per_sample;
            // a tied one goes a little into the next, so that it finds it there
            let long = if get(2) > 0.5 { whole * 1.02 + 2.0 } else { whole * g(P::gate) };
            let left = now.at as f64 + long.max(1.0);
            if get(2) > 0.5 {
                *tied = Some(pitch);
            }
            if before == Some(pitch) && let Some(l) = later.0.iter_mut().find(|l| l.pitch == pitch && l.vel == 0.0) {
                l.left = left;
                return;
            }
            base.made.on(out, now.at, pitch, vel);
            later.push(Later { left, pitch, vel: 0.0, key: 0 });
        });
        if self.alone.shown == 0 {
            self.tied = None;
        }
    }

    /// Only the curve: the notes went out already.
    fn process(&mut self, cx: &Context, p: &[f64], _: &Inputs, out: &mut [Signal]) {
        let slow = crate::dsp::pole(0.0005 + 0.2 * p[P::smooth as usize].powi(2), cx.sr / BLOCK as f64);
        let from = self.at;
        self.at += (self.curve - self.at) * slow;
        for i in 0..BLOCK {
            let x = from + (self.at - from) * (i + 1) as f64 / BLOCK as f64;
            (out[1].l[i], out[1].r[i]) = (x, x);
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.alone.tell(said);
        said[17] = self.at;
    }
}

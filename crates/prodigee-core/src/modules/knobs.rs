use crate::catalog::{Place, Spec, Track, choice, lin};
use crate::engine::Processor;

const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    k1: lin("1", "Knobs", 0.0, 1.0, 0.0, ""),
    k2: lin("2", "Knobs", 0.0, 1.0, 0.0, ""),
    k3: lin("3", "Knobs", 0.0, 1.0, 0.0, ""),
    k4: lin("4", "Knobs", 0.0, 1.0, 0.0, ""),
    k5: lin("5", "Knobs", 0.0, 1.0, 0.0, ""),
    k6: lin("6", "Knobs", 0.0, 1.0, 0.0, ""),
    k7: lin("7", "Knobs", 0.0, 1.0, 0.0, ""),
    k8: lin("8", "Knobs", 0.0, 1.0, 0.0, ""),
    b1: choice("A", "Buttons", SWITCH, 0),
    b2: choice("B", "Buttons", SWITCH, 0),
    b3: choice("C", "Buttons", SWITCH, 0),
    b4: choice("D", "Buttons", SWITCH, 0),
}

pub static SPEC: Spec = Spec {
    kind: "knobs",
    title: "Knobs",
    about: "Eight knobs and four buttons that move those of other modules, several at once: with it a chain becomes a single instrument. It has no sound nor cables. The operation `link` ties one of them (k1…k8, b1…b4) to a parameter of any module, from `low` to `high`, which are values of that parameter; from then on that parameter follows it. They can be automated and tied to a MIDI controller as any other.",
    color: [96, 88, 60],
    params: PARAMS,
    inputs: &[],
    outputs: &[],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Knobs),
};

struct Knobs;

impl Processor for Knobs {}

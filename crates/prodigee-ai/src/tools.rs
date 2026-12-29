use anthropic::types::beta::messages::{BetaTool, BetaToolInputSchema};
use prodigee_core::catalog::CATALOG;
use prodigee_core::modules::player::chords::{MASKS, SCALES};
use prodigee_core::ops::Op;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct EditInput {
    pub summary: String,
    pub ops: Vec<Op>,
}

#[derive(Deserialize)]
pub struct ListenInput {
    #[serde(default = "one")]
    pub from_bar: f32,
    #[serde(default = "four")]
    pub bars: f32,
}

#[derive(Deserialize)]
pub struct FindInput {
    pub id: Option<String>,
    pub clip: Option<u32>,
    #[serde(default = "one")]
    pub from_bar: f32,
    pub bars: Option<f32>,
}

#[derive(Deserialize)]
pub struct PluginsInput {
    #[serde(default)]
    pub words: String,
}

#[derive(Deserialize)]
pub struct MatchInput {
    pub id: String,
    pub reference: String,
    #[serde(default = "six")]
    pub bands: usize,
}

#[derive(Deserialize)]
pub struct FinishInput {
    pub id: String,
    pub lufs: f64,
}

#[derive(Deserialize)]
pub struct TuneInput {
    pub id: String,
    pub clip: u32,
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub scale: Option<String>,
    #[serde(default)]
    pub straight: Option<f32>,
    #[serde(default)]
    pub drift: Option<f32>,
    #[serde(default)]
    pub vibrato: Option<f32>,
    #[serde(default)]
    pub throat: Option<f32>,
    #[serde(default)]
    pub level: Option<f32>,
    /// If several notes sound at once. Without it, as it seems.
    #[serde(default)]
    pub several: Option<bool>,
    #[serde(default)]
    pub grid: Option<f32>,
    #[serde(default = "one")]
    pub strength: f32,
    /// Of some notes only, from 1.
    #[serde(default)]
    pub notes: Option<Vec<usize>>,
    #[serde(default)]
    pub semitones: Option<f32>,
}

fn six() -> usize {
    6
}

fn one() -> f32 {
    1.0
}

fn four() -> f32 {
    4.0
}

fn schema() -> Value {
    let kinds: Vec<_> = CATALOG.iter().map(|s| s.kind).filter(|k| *k != "output").collect();
    let op = |name: &str, required: &[&str], mut properties: Value| {
        properties["op"] = json!({"const": name});
        let mut all = vec!["op"];
        all.extend(required);
        json!({"type": "object", "properties": properties, "required": all, "additionalProperties": false})
    };
    let id = json!({"type": "string"});
    let port = json!({"type": "string", "description": "module.port"});
    let params = json!({
        "type": "object",
        "description": "Parameter to value: a number in its unit, or the name of the choice",
        "additionalProperties": {"type": ["number", "string"]}
    });
    let note = json!({
        "type": "object",
        "properties": {
            "step": {"type": "number", "description": "From the start of the clip"},
            "pitch": {"type": "integer"},
            "len": {"type": "number", "description": "In steps; 1 if missing"},
            "vel": {"type": "number", "description": "0 to 1; 0.8 if missing"}
        },
        "required": ["step", "pitch"],
        "additionalProperties": false
    });
    json!({
        "type": "object",
        "properties": {
            "summary": {"type": "string", "description": "What this does, in a few words and in the person's language. It is shown in the chat and in undo"},
            "ops": {"type": "array", "items": {"anyOf": [
                op("add", &["kind", "id"], json!({"kind": {"anyOf": [{"enum": kinds}, {"type": "string", "description": "A plugin of this computer, as `plugins` writes it"}]}, "id": id, "params": params})),
                op("remove", &["id"], json!({"id": id})),
                op("set", &["id", "params"], json!({"id": id, "params": params})),
                op("preset", &["id", "name"], json!({"id": id, "name": {"type": "string", "description": "One of the presets of its kind: all its knobs change"}})),
                op("sample", &["id"], json!({"id": id, "take": {"type": "string", "description": "A take that is already in the project; without it, none"}})),
                op("connect", &["from", "to"], json!({"from": port, "to": port})),
                op("disconnect", &["to"], json!({"to": port})),
                op("clip", &["id", "clip"], json!({
                    "id": id,
                    "clip": {"type": "integer", "description": "Its number, unique in the track. If it exists, only what is given changes"},
                    "start": {"type": "number", "description": "Step of the song"},
                    "len": {"type": "number", "description": "Steps that it takes up in the song"},
                    "cycle": {"type": "number", "description": "The content repeats every so many steps until len; 0 so that it does not"},
                    "notes": {"type": "array", "items": note}
                })),
                op("copy_clip", &["id", "clip", "new", "start"], json!({"id": id, "clip": {"type": "integer"}, "new": {"type": "integer", "description": "Number of the copy"}, "start": {"type": "number"}})),
                op("remove_clip", &["id", "clip"], json!({"id": id, "clip": {"type": "integer"}})),
                op("tempo", &["bpm"], json!({"bpm": {"type": "number"}})),
                op("tempos", &["points"], json!({"points": {"type": "array", "description": "The tempo along the song, in straight lines between points; two at the same step make a jump. Empty: it does not change", "items": {"type": "object", "properties": {"step": {"type": "number"}, "value": {"type": "number", "description": "bpm"}}, "required": ["step", "value"], "additionalProperties": false}}})),
                op("meters", &["meters"], json!({"meters": {"type": "array", "description": "All the changes of the bars; 4/4 until the first", "items": {"type": "object", "properties": {"step": {"type": "number"}, "beats": {"type": "integer"}, "unit": {"type": "integer", "description": "4 or 8"}}, "required": ["step", "beats", "unit"], "additionalProperties": false}}})),
                op("markers", &["markers"], json!({"markers": {"type": "array", "description": "All the names of parts of the song: verse, chorus…", "items": {"type": "object", "properties": {"step": {"type": "number"}, "name": {"type": "string"}}, "required": ["step", "name"], "additionalProperties": false}}})),
                op("automate", &["id", "param", "points"], json!({
                    "id": id, "param": {"type": "string"},
                    "points": {"type": "array", "description": "The song moves this knob: straight lines between points, or jumps where it is a choice. Empty: it no longer moves it", "items": {"type": "object", "properties": {"step": {"type": "number"}, "value": {"type": ["number", "string"]}}, "required": ["step", "value"], "additionalProperties": false}},
                    "from": {"type": "number", "description": "Only between these steps; without them, all of its lane"},
                    "to": {"type": "number"}
                })),
                op("mark", &["id", "clip"], json!({"id": id, "clip": {"type": "integer"}, "name": {"type": "string"}, "color": {"type": "integer", "description": "0 to 15"}, "mute": {"type": "boolean"}})),
                op("track", &["id"], json!({
                    "id": id, "name": {"type": "string"}, "color": {"type": "integer", "description": "0 to 15"},
                    "groove": {"type": "object", "description": "How it plays its notes, all four at once", "properties": {
                        "swing": {"type": "number", "description": "Its own, 0 to 1; without it, that of the song"},
                        "late": {"type": "number", "description": "Steps behind the others, -1 to 1"},
                        "loose": {"type": "number", "description": "0 to 1: how far notes fall from their place"},
                        "accent": {"type": "number", "description": "0 to 1: louder on the beats"}
                    }, "additionalProperties": false}
                })),
                op("zones", &["id", "zones"], json!({"id": id, "zones": {"type": "array", "description": "All the samples of a sampler, slicer, pads or beat_drum, with takes that are in the project", "items": {"type": "object", "properties": {
                    "take": {"type": "string"}, "root": {"type": "number", "description": "Key at which it sounds as it is"},
                    "low": {"type": "integer"}, "high": {"type": "integer"}, "soft": {"type": "number"}, "hard": {"type": "number"},
                    "gain": {"type": "number", "description": "dB"}, "pan": {"type": "number"}, "start": {"type": "number", "description": "0 to 1"}, "end": {"type": "number"},
                    "looping": {"enum": ["off", "forward", "ping_pong", "held"]}, "loop_start": {"type": "number"}, "loop_end": {"type": "number"},
                    "reverse": {"type": "boolean"}, "turn": {"type": "integer"}, "choke": {"type": "integer"}, "slices": {"type": "array", "items": {"type": "number"}}
                }, "required": ["take"], "additionalProperties": false}}})),
                op("sing", &["id", "clip", "text"], json!({"id": id, "clip": {"type": "integer"}, "text": {"type": "string", "description": "The words of a clip of a `singer`, as they are written: they are cut in syllables, one for each note in order. `-` alone holds the syllable before in one more note, `~` joins two words in one, as in `que~es`"}})),
                op("library", &["id", "sound"], json!({"id": id, "sound": {"type": "string", "description": "One of the library of recorded instruments, by its name: all its samples and its knobs, for a `sampler`. Its kits go in `pads` and `beat_drum` too, and `prism`, `elastic` and others that play one sample take one of its notes. `set` goes after it"}})),
                op("route", &["id"], json!({"id": id, "to": {"type": "string", "description": "The channel that this channel goes to, as a group; without it, the master"}})),
                op("link", &["id", "param", "to", "key", "low", "high"], json!({
                    "id": {"type": "string", "description": "A module of kind `knobs`"}, "param": {"type": "string", "description": "k1 to k8, or b1 to b4"},
                    "to": {"type": "string", "description": "The module that it moves"}, "key": {"type": "string", "description": "Its parameter"},
                    "low": {"type": ["number", "string"], "description": "Its value with the knob at 0"}, "high": {"type": ["number", "string"], "description": "And at 1; it can be the lower one"}
                })),
                op("unlink", &["to", "key"], json!({"to": id, "key": {"type": "string"}})),
                op("block", &["block"], json!({"block": {"type": "integer", "description": "1 to 32. If it exists, only what is given changes"}, "name": {"type": "string"}, "color": {"type": "integer", "description": "0 to 15"}, "len": {"type": "number", "description": "Steps; 64 if missing"}})),
                op("copy_block", &["block", "new"], json!({"block": {"type": "integer"}, "new": {"type": "integer"}})),
                op("remove_block", &["block"], json!({"block": {"type": "integer"}})),
                op("gather_block", &["block", "from", "to"], json!({"block": {"type": "integer", "description": "A new one, with a copy of what the tracks have between these steps"}, "from": {"type": "number"}, "to": {"type": "number"}})),
                op("look", &[], json!({"block": {"type": "integer", "description": "The operations on clips and curves that come after are of this block; without it, of the song"}})),
                op("place", &["place"], json!({
                    "place": {"type": "integer", "description": "Its number, unique. If it exists, only what is given changes"},
                    "block": {"type": "integer"}, "start": {"type": "number", "description": "Step of the song"}, "len": {"type": "number", "description": "The block repeats until here"},
                    "offset": {"type": "number", "description": "Steps of the block that are skipped at the beginning"},
                    "mute": {"type": "array", "description": "Modules whose clips do not sound here, or module.param for a curve", "items": {"type": "string"}}
                })),
                op("unplace", &["place"], json!({"place": {"type": "integer"}})),
                op("blocks", &["on"], json!({"on": {"type": "boolean", "description": "Whether the blocks sound in the song"}})),
                op("swing", &["amount"], json!({"amount": {"type": "number", "description": "0 to 1"}})),
                op("loop", &["on", "start", "end"], json!({"on": {"type": "boolean"}, "start": {"type": "number"}, "end": {"type": "number"}})),
                op("move", &["id", "index"], json!({"id": id, "index": {"type": "integer", "description": "Place in the rack, 0 is the top"}}))
            ]}}
        },
        "required": ["summary", "ops"]
    })
}

/// What can be asked for, by whoever does it.
pub struct Tool {
    pub name: &'static str,
    pub about: &'static str,
    /// Of what it is given.
    pub schema: Value,
    /// It changes nothing.
    pub reads: bool,
}

pub fn listed() -> Vec<Tool> {
    let tool = |name, about, schema| Tool { name, about, schema, reads: matches!(name, "listen" | "find_key" | "plugins" | "get_rack") };
    vec![
        tool("edit_rack", "Changes the project. All the operations are applied, in order, or none if one is wrong; then the error says which and why.", schema()),
        tool(
            "listen",
            "Renders a part of the song, without interrupting the person, and measures the mix and what each module gives: peak, loudness, crest, stereo correlation and balance of six bands.",
            json!({"type": "object", "properties": {
                "from_bar": {"type": "number", "description": "The first bar is 1, which is what it takes if missing. Choose one where what matters is playing"},
                "bars": {"type": "number", "description": "1 to 64; 4 if missing"}
            }}),
        ),
        tool(
            "find_key",
            "Hears the key, the chords with their seconds, the tempo and the tuning of a clip of recorded sound, or of a part of the song. Use it before writing something that has to go with a recording, or to check what a song has become.",
            json!({"type": "object", "properties": {
                "id": {"type": "string", "description": "An audio track; without it, the song"},
                "clip": {"type": "integer", "description": "Its clip; 1 if missing"},
                "from_bar": {"type": "number", "description": "Of the song: 1 if missing"},
                "bars": {"type": "number", "description": "Of the song: 2 to 128; 16 if missing"}
            }}),
        ),
        tool(
            "match_tone",
            "Finds the bands that give to what goes into an `equalizer` the balance of another module or of a recording, and puts them in it instead of those it had. It listens to the whole song. The equalizer has to be connected already.",
            json!({"type": "object", "properties": {
                "id": {"type": "string", "description": "The equalizer"},
                "reference": {"type": "string", "description": "What to sound like: the id of a module, or the name of a recorded sound"},
                "bands": {"type": "integer", "description": "How many at most, 1 to 16; 6 if missing"}
            }, "required": ["id", "reference"]}),
        ),
        tool(
            "finish_mix",
            "Listens to the whole song and sets all the knobs of a `finisher` for a loudness: balance, compression, width and limiter. The finisher has to be connected already, in the insert of the master. Afterwards `listen` and correct what does not suit the song.",
            json!({"type": "object", "properties": {
                "id": {"type": "string", "description": "The finisher"},
                "lufs": {"type": "number", "description": "How loud: -14 quiet, -10 a song, -8 loud"}
            }, "required": ["id", "lufs"]}),
        ),
        tool(
            "tune_audio",
            "Hears the notes of a clip of recorded sound, a voice or an instrument, also when several sound at once as in a piano or a guitar, and moves each one in pitch, in time and in level, keeping its timbre: a major chord can become minor. With only `id` and `clip` it changes nothing: it tells what is sung, with how many cents each note is off, which also serves to write an accompaniment. The recording is never lost.",
            json!({"type": "object", "properties": {
                "id": {"type": "string", "description": "The audio track"},
                "clip": {"type": "integer"},
                "root": {"enum": ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"], "description": "With `scale`: each note goes to the nearest of that scale"},
                "scale": {"enum": SCALES[..MASKS.len()]},
                "straight": {"type": "number", "description": "0 to 1: how much of the vibrato and the slides is taken away"},
                "drift": {"type": "number", "description": "0 to 1: how much of its slow way up or down is taken away, leaving the vibrato. One voice only"},
                "vibrato": {"type": "number", "description": "-1 none, 0 as it was, 1 twice as wide, up to 3. One voice only"},
                "throat": {"type": "number", "description": "Semitones, -12 to 12: a smaller or bigger person with the same pitch. One voice only"},
                "level": {"type": "number", "description": "dB, -60 (silence) to 24"},
                "several": {"type": "boolean", "description": "True if several notes sound at once, false for one voice. Without it, as it was heard"},
                "grid": {"type": "number", "description": "Each note goes to the nearest multiple of so many steps"},
                "strength": {"type": "number", "description": "0 to 1: how far on the way to the scale and to the grid; 1 if missing. 0.6 to 0.8 sounds like a person"},
                "notes": {"type": "array", "items": {"type": "integer"}, "description": "Only these, by the number that this tool gives them; without it, all"},
                "semitones": {"type": "number", "description": "Up or down from where they are"}
            }, "required": ["id", "clip"]}),
        ),
        tool(
            "plugins",
            "The plugins that are installed in this computer, with the kind to add each one. Of those that say exactly one, also its ports and parameters.",
            json!({"type": "object", "properties": {"words": {"type": "string", "description": "Part of its name, its maker, or `instrument` or `effect`; without it, all"}}}),
        ),
        tool("get_rack", "The state of the project now, in case the person changed something while you worked.", json!({"type": "object", "properties": {}})),
    ]
}

pub fn all() -> impl Iterator<Item = BetaTool> {
    listed().into_iter().map(|t| BetaTool::new(t.name, BetaToolInputSchema::from_raw(t.schema)).description(t.about.to_string()).eager_input_streaming(true))
}

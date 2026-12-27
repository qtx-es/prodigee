use anthropic::types::beta::messages::{BetaTool, BetaToolInputSchema};
use prodigee_core::catalog::CATALOG;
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
pub struct MatchInput {
    pub id: String,
    pub reference: String,
    #[serde(default = "six")]
    pub bands: usize,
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
                op("add", &["kind", "id"], json!({"kind": {"enum": kinds}, "id": id, "params": params})),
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
                op("swing", &["amount"], json!({"amount": {"type": "number", "description": "0 to 1"}})),
                op("loop", &["on", "start", "end"], json!({"on": {"type": "boolean"}, "start": {"type": "number"}, "end": {"type": "number"}})),
                op("move", &["id", "index"], json!({"id": id, "index": {"type": "integer", "description": "Place in the rack, 0 is the top"}}))
            ]}}
        },
        "required": ["summary", "ops"]
    })
}

pub fn all() -> [BetaTool; 4] {
    let tool = |name: &str, about: &str, schema| BetaTool::new(name, BetaToolInputSchema::from_raw(schema)).description(about.to_string()).eager_input_streaming(true);
    [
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
            "match_tone",
            "Finds the bands that give to what goes into an `equalizer` the balance of another module or of a recording, and puts them in it instead of those it had. It listens to the whole song. The equalizer has to be connected already.",
            json!({"type": "object", "properties": {
                "id": {"type": "string", "description": "The equalizer"},
                "reference": {"type": "string", "description": "What to sound like: the id of a module, or the name of a recorded sound"},
                "bands": {"type": "integer", "description": "How many at most, 1 to 16; 6 if missing"}
            }, "required": ["id", "reference"]}),
        ),
        tool("get_rack", "The state of the project now, in case the person changed something while you worked.", json!({"type": "object", "properties": {}})),
    ]
}

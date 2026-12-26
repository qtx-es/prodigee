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
    #[serde(default = "four")]
    pub bars: f32,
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
            "step": {"type": "number", "description": "From 0"},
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
                op("connect", &["from", "to"], json!({"from": port, "to": port})),
                op("disconnect", &["to"], json!({"to": port})),
                op("pattern", &["id", "steps", "notes"], json!({
                    "id": id,
                    "slot": {"type": "integer", "description": "0 to 3; 0 if missing"},
                    "steps": {"type": "integer", "description": "Length, from 1 to 128"},
                    "notes": {"type": "array", "items": note}
                })),
                op("tempo", &["bpm"], json!({"bpm": {"type": "number"}})),
                op("move", &["id", "index"], json!({"id": id, "index": {"type": "integer", "description": "Place in the rack, 0 is the top"}}))
            ]}}
        },
        "required": ["summary", "ops"]
    })
}

pub fn all() -> [BetaTool; 3] {
    let tool = |name: &str, about: &str, schema| BetaTool::new(name, BetaToolInputSchema::from_raw(schema)).description(about.to_string()).eager_input_streaming(true);
    [
        tool("edit_rack", "Changes the project. All the operations are applied, in order, or none if one is wrong; then the error says which and why.", schema()),
        tool(
            "listen",
            "Renders the song from the start, without interrupting the person, and measures the mix and what each module gives: peak, loudness, crest, stereo correlation and balance of six bands.",
            json!({"type": "object", "properties": {"bars": {"type": "number", "description": "1 to 32; 4 if missing. Enough to cover the longest pattern"}}}),
        ),
        tool("get_rack", "The state of the project now, in case the person changed something while you worked.", json!({"type": "object", "properties": {}})),
    ]
}

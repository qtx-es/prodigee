//! The program as others start it: `prodigee --mcp song.prodigee`.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u32,
}

impl Client {
    fn start(folder: &Path, song: &str) -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prodigee")).args(["--mcp", song]).current_dir(folder).env("XDG_STATE_HOME", folder.join("state")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        Client { input: child.stdin.take(), output: BufReader::new(child.stdout.take().unwrap()), child, next: 0 }
    }

    fn send(&mut self, text: &str) {
        writeln!(self.input.as_mut().unwrap(), "{text}").unwrap();
    }

    fn read(&mut self) -> Value {
        let mut text = String::new();
        self.output.read_line(&mut text).unwrap();
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text:?}"))
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string());
        let answer = self.read();
        assert_eq!((&answer["jsonrpc"], &answer["id"]), (&json!("2.0"), &json!(id)), "{answer}");
        answer
    }

    /// The text, and whether it went well.
    fn tool(&mut self, name: &str, input: Value) -> (String, bool) {
        let answer = self.ask("tools/call", json!({"name": name, "arguments": input}));
        let result = &answer["result"];
        (result["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{answer}")).into(), result["isError"] == false)
    }

    fn good(&mut self, name: &str, input: Value) -> String {
        let (text, good) = self.tool(name, input);
        assert!(good, "{name}: {text}");
        text
    }

    fn bad(&mut self, name: &str, input: Value) -> String {
        let (text, good) = self.tool(name, input);
        assert!(!good, "{name}: {text}");
        text
    }

    fn end(mut self) {
        self.input = None;
        assert!(self.child.wait().unwrap().success());
    }
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("prodigee-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn both_ways_of_the_protocol_are_spoken() {
    let folder = folder("mcp-words");
    let mut c = Client::start(&folder, "new.prodigee");
    // the one before, which starts with a greeting
    let hello = c.ask("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}));
    assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(c.ask("initialize", json!({"protocolVersion": "1999-01-01"}))["result"]["protocolVersion"], "2025-11-25");
    c.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert_eq!(c.ask("ping", json!({}))["result"], json!({}));
    let list = c.ask("tools/list", json!({}));
    let names: Vec<_> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(["guide", "get_rack", "edit_rack", "listen", "save", "export"].iter().all(|n| names.contains(n)), "{names:?}");
    assert!(!names.contains(&"play"), "nobody would hear it");
    assert!(list["result"]["tools"].as_array().unwrap().iter().all(|t| t["inputSchema"]["type"] == "object"));
    // and the one of now
    let meta = |v: &str| json!({"_meta": {"io.modelcontextprotocol/protocolVersion": v, "io.modelcontextprotocol/clientCapabilities": {}}});
    let found = c.ask("server/discover", meta("2026-07-28"));
    assert_eq!((&found["result"]["resultType"], &found["result"]["supportedVersions"]), (&json!("complete"), &json!(["2026-07-28"])));
    let list = c.ask("tools/list", meta("2026-07-28"));
    assert!(list["result"]["ttlMs"].is_number() && list["result"]["resultType"] == "complete");
    let other = c.ask("tools/list", meta("1900-01-01"));
    assert_eq!((&other["error"]["code"], &other["error"]["data"]["supported"]), (&json!(-32022), &json!(["2026-07-28"])));
    // what is wrong does not end it
    assert_eq!(c.ask("nothing", json!({}))["error"]["code"], -32601);
    assert_eq!(c.ask("tools/call", json!({"name": "play"}))["error"]["code"], -32602);
    c.send("{half");
    assert_eq!(c.read()["error"]["code"], -32700);
    c.send("[]");
    assert_eq!(c.read()["error"]["code"], -32600);
    c.bad("edit_rack", json!({"nothing": 1}));
    c.bad("export", json!({"path": 3}));
    c.end();
    assert!(!folder.join("new.prodigee").exists());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_song_is_made_without_a_window() {
    let folder = folder("mcp-song");
    let mut c = Client::start(&folder, "song.prodigee");
    let guide = c.good("guide", json!({}));
    assert!(guide.contains("- twin: ") && guide.contains("A step is a sixteenth") && guide.contains("`edit_rack`") && guide.len() < 40_000, "{}", guide.len());
    assert!(c.good("guide", json!({"kinds": ["twin", "channel"]})).contains("cutoff"));
    c.bad("guide", json!({"kinds": ["piano_of_cola"]}));
    c.good("edit_rack", json!({"summary": "A bass", "ops": [
        {"op": "add", "kind": "twin", "id": "bass"}, {"op": "add", "kind": "channel", "id": "bass_ch"}, {"op": "connect", "from": "bass.out", "to": "bass_ch.in"},
        {"op": "clip", "id": "bass", "clip": 1, "start": 0, "len": 32, "cycle": 16, "notes": [{"step": 0, "pitch": 36, "len": 4}, {"step": 8, "pitch": 43, "len": 4}]}
    ]}));
    assert!(c.good("get_rack", json!({})).contains("bass"));
    assert!(c.good("listen", json!({"from_bar": 1, "bars": 1})).contains("lufs"));
    let tone = concat!(env!("CARGO_MANIFEST_DIR"), "/../prodigee-core/tests/sounds/tone.flac");
    let said = c.good("import", json!({"paths": [tone, tone], "bar": 2}));
    assert!(said.contains("audio1") && said.contains("audio2"), "{said}");
    c.bad("import", json!({"paths": ["nothing.wav"]}));
    c.bad("import", json!({"paths": [tone], "track": "bass"}));
    assert!(c.bad("edit_rack", json!({"summary": "Listen to the room", "ops": [{"op": "set", "id": "audio1", "params": {"rec": "on"}}]})).contains("microphone"));
    assert!(c.good("undo", json!({})).starts_with("Undone: "));
    c.good("redo", json!({}));

    // it goes to files, and never over others by mistake
    assert!(c.bad("open", json!({})).contains("not saved"));
    c.good("save", json!({}));
    let (song, _) = prodigee::app::load(&folder.join("song.prodigee")).unwrap();
    assert_eq!(song.modules.iter().filter(|m| m.kind == "audio").count(), 2);
    std::fs::write(folder.join("mine.prodigee"), "mine").unwrap();
    std::fs::write(folder.join("mine.wav"), "mine").unwrap();
    c.bad("save", json!({"path": "mine.prodigee"}));
    c.bad("save", json!({"path": "mine.txt"}));
    c.bad("export", json!({"path": "mine.wav"}));
    assert!(["mine.wav", "mine.prodigee"].iter().all(|f| std::fs::read(folder.join(f)).unwrap() == b"mine"));
    assert!(c.good("export", json!({"path": "mix.flac", "from_bar": 2, "bars": 1, "lufs": -23})).contains("LUFS"));
    let mix = prodigee_core::sounds::read(&std::fs::read(folder.join("mix.flac")).unwrap()).unwrap();
    let bar = 16.0 * 15.0 / song.tempo;
    assert!((mix.seconds() - bar - 2.5).abs() < 0.05, "{} and a bar is {bar}", mix.seconds());
    c.good("export", json!({"path": "parts", "stems": true}));
    assert_eq!(std::fs::read_dir(folder.join("parts")).unwrap().count(), 3);
    c.bad("export", json!({"path": "parts", "stems": true}));
    c.good("open", json!({}));
    assert!(!c.good("get_rack", json!({})).contains("bass"));
    c.good("open", json!({"path": "song.prodigee"}));

    // what is not saved is offered later, and not lost
    c.good("edit_rack", json!({"summary": "Faster", "ops": [{"op": "tempo", "bpm": 171}]}));
    c.end();
    let left: Vec<_> = std::fs::read_dir(folder.join("state/prodigee/unsaved")).unwrap().flatten().collect();
    assert_eq!(left.len(), 1);
    assert!(std::fs::read_to_string(left[0].path().join("song.json")).unwrap().contains("171"));
    assert_ne!(prodigee::app::load(&folder.join("song.prodigee")).unwrap().0.tempo, 171.0);
    std::fs::remove_dir_all(folder).unwrap();
}

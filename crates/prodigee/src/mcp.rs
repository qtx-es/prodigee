//! The Model Context Protocol, by the standard input and output: other programs
//! work with a song that is open in a window, or with one that has none.
//! https://modelcontextprotocol.io/specification/2026-07-28

use crate::app::App;
use crate::outside::{self, Answer, Line};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Each request says its version, and there is no greeting.
const NOW: &str = "2026-07-28";
/// Those that start with `initialize`.
const BEFORE: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

type Do = Arc<dyn Fn(&str, Value) -> Answer + Send + Sync>;

struct Server<W> {
    /// The song is in a window.
    window: bool,
    does: Do,
    out: Mutex<W>,
    /// Those that are being done, and those of them that nobody waits for.
    going: Mutex<HashSet<String>>,
}

fn who() -> Value {
    json!({"name": "prodigee", "title": "prodigee", "version": env!("CARGO_PKG_VERSION")})
}

impl<W: Write + Send + 'static> Server<W> {
    fn say(&self, message: &Value) {
        let mut out = self.out.lock().unwrap_or_else(|e| e.into_inner());
        // if nobody reads, the input ends too
        let _ = writeln!(out, "{message}").and_then(|()| out.flush());
    }

    fn error(&self, id: &Value, code: i32, message: &str, data: Option<Value>) {
        let mut error = json!({"code": code, "message": message});
        if let Some(data) = data {
            error["data"] = data;
        }
        self.say(&json!({"jsonrpc": "2.0", "id": id, "error": error}));
    }

    fn result(&self, id: &Value, modern: bool, mut result: Value) {
        if modern {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({"io.modelcontextprotocol/serverInfo": who()});
        }
        self.say(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    fn instructions(&self) -> String {
        let place = if self.window {
            "The song is the one that the person has open in the window of prodigee: they see and hear each change, and can undo it."
        } else {
            "The song has no window, so nobody hears it: use `export` for that. Nothing is written in its file until `save`."
        };
        format!("prodigee is a studio for making music: a rack of synths, drums, effects and recordings, with a desk and a sequencer. {place} Call `guide` once before working, and `guide` with `kinds` before using a module that you do not know.")
    }

    /// A message, which is a line. What takes long is done in another thread.
    fn read(self: &Arc<Self>, text: &str) -> Option<std::thread::JoinHandle<()>> {
        let message: Value = match serde_json::from_str(text) {
            Ok(message) => message,
            Err(e) => {
                self.error(&Value::Null, -32700, &format!("Parse error: {e}"), None);
                return None;
            }
        };
        let id = message.get("id").filter(|i| i.is_string() || i.is_number()).cloned();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            // the answers to what we never ask are nothing
            if message.get("result").is_none() && message.get("error").is_none() {
                self.error(&id.unwrap_or_default(), -32600, "Invalid request", None);
            }
            return None;
        };
        let params = &message["params"];
        let Some(id) = id else {
            if method == "notifications/cancelled" {
                self.going.lock().unwrap_or_else(|e| e.into_inner()).remove(&params["requestId"].to_string());
            }
            return None;
        };
        let version = params["_meta"].get("io.modelcontextprotocol/protocolVersion").map(|v| v.as_str().unwrap_or_default());
        if let Some(version) = version.filter(|v| *v != NOW) {
            self.error(&id, -32022, "Unsupported protocol version", Some(json!({"supported": [NOW], "requested": version})));
            return None;
        }
        let modern = version.is_some();
        match method {
            "server/discover" => self.result(&id, true, json!({"supportedVersions": [NOW], "capabilities": {"tools": {}}, "instructions": self.instructions(), "ttlMs": 3_600_000, "cacheScope": "private"})),
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let version = BEFORE.iter().find(|v| **v == asked).unwrap_or(&BEFORE[0]);
                self.result(&id, false, json!({"protocolVersion": version, "capabilities": {"tools": {}}, "serverInfo": who(), "instructions": self.instructions()}));
            }
            "ping" => self.result(&id, modern, json!({})),
            "tools/list" => {
                let mut list = json!({"tools": outside::tools(self.window)});
                if modern {
                    (list["ttlMs"], list["cacheScope"]) = (json!(3_600_000), json!("private"));
                }
                self.result(&id, modern, list);
            }
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or_default().to_string();
                if !outside::tools(self.window).iter().any(|t| t["name"] == *name) {
                    self.error(&id, -32602, &format!("Unknown tool: {name}"), None);
                    return None;
                }
                let mut input = params.get("arguments").filter(|a| !a.is_null()).cloned().unwrap_or_else(|| json!({}));
                outside::whole_paths(&mut input);
                self.going.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string());
                let server = self.clone();
                return Some(std::thread::spawn(move || {
                    let does = std::panic::AssertUnwindSafe(|| (server.does)(&name, input));
                    let answer = std::panic::catch_unwind(does).unwrap_or_else(|_| Err("that made prodigee fail".into()));
                    if server.going.lock().unwrap_or_else(|e| e.into_inner()).remove(&id.to_string()) {
                        let (text, wrong) = answer.map_or_else(|e| (e, true), |t| (t, false));
                        server.result(&id, modern, json!({"content": [{"type": "text", "text": text}], "isError": wrong}));
                    }
                }));
            }
            _ => self.error(&id, -32601, &format!("Method not found: {method}"), None),
        }
        None
    }
}

/// Until the input ends, and what was asked for is done.
fn serve(input: impl BufRead, out: impl Write + Send + 'static, window: bool, does: Do, ended: impl FnOnce()) {
    let server = Arc::new(Server { window, does, out: Mutex::new(out), going: Mutex::default() });
    let mut going = Vec::new();
    for text in input.split(b'\n') {
        let Ok(text) = text else { break };
        if text.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        going.retain(|g: &std::thread::JoinHandle<()>| !g.is_finished());
        going.extend(server.read(&String::from_utf8_lossy(&text)));
    }
    ended();
    for g in going {
        let _ = g.join();
    }
}

/// With the song of the window that is open, now or later.
#[cfg(unix)]
pub fn window() -> Result<(), String> {
    let path = outside::door().ok_or("there is no folder to find the window in")?;
    serve(std::io::stdin().lock(), std::io::stdout(), true, Arc::new(move |name, input| outside::knock(&path, name, &input)), || {});
    Ok(())
}

#[cfg(not(unix))]
pub fn window() -> Result<(), String> {
    Err("here it only works with a song: prodigee --mcp song.prodigee".into())
}

/// With a song that has no window. One that is not there is new.
pub fn alone(path: PathBuf) -> Result<(), String> {
    if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("prodigee")) {
        return Err(format!("{}: a song ends in .prodigee", path.display()));
    }
    let path = std::path::absolute(&path).map_err(|e| e.to_string())?;
    serve_alone(path, crate::safe::root(), std::io::BufReader::new(std::io::stdin()), std::io::stdout())
}

/// `aside`: where what is not saved is left, to be offered by the next window.
pub fn serve_alone(path: PathBuf, aside: Option<PathBuf>, input: impl BufRead + Send + 'static, out: impl Write + Send + 'static) -> Result<(), String> {
    let (project, takes) = if path.exists() { crate::app::load(&path)? } else { Default::default() };
    let (line, calls) = Line::new(|| {});
    let mut app = App::alone(project, takes, path, aside);
    std::thread::spawn(move || {
        let does: Do = Arc::new({
            let line = line.clone();
            move |name, input| outside::run(name, input, &line)
        });
        // the one that asks can stop waiting for us at any moment after this
        serve(input, out, false, does, || drop(line.rest()));
    });
    app.attend(calls)
}

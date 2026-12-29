#![recursion_limit = "256"]
//! Claude at the rack. It runs in its own thread; it never touches the project,
//! but asks the panel to do it with the same operations that a person uses.

mod tools;

pub use tools::{Tool, listed};

use anthropic::error::{ApiErrorKind, CallError};
use anthropic::types::beta::messages::{
    BetaCacheControl, BetaCompact20260112Edit, BetaContentBlock, BetaContextManagementConfig, BetaEffortLevel, BetaFallbacksParam, BetaMessage, BetaMessageParam, BetaOutputConfig, BetaStopReason, BetaTextBlockParam,
    BetaToolResultBlockParam, BetaToolUseBlock, MessageCreateParams,
};
use anthropic::{Client, ConfigError};
use prodigee_core::analysis::listen;
use prodigee_core::catalog;
use prodigee_core::hearing::Hearing;
use prodigee_core::melody::{Kind, Melody, Piece, Shape, Time, to_grid, tune};
use prodigee_core::modules::player::chords::{MASKS, SCALES};
use prodigee_core::ops::Op;
use prodigee_core::project::{Clip, Content, Point, Project};
use prodigee_core::library;
use prodigee_core::take::{Take, Takes};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, channel};
use tokio::sync::{mpsc, oneshot};

const MODEL: &str = "claude-opus-5-6";
const MAX_ROUNDS: usize = 24;

pub enum Event {
    /// A piece of the answer.
    Text(String),
    /// What it is doing meanwhile.
    Working(&'static str),
    /// To be applied as one step of undo; the answer goes back to Claude.
    Edit { summary: String, ops: Vec<Op>, reply: oneshot::Sender<Result<(), String>> },
    /// A new sound for the project; its name goes back.
    Take { take: Take, reply: oneshot::Sender<String> },
    /// It needs the project as it is now.
    Snapshot(oneshot::Sender<(Project, Takes)>),
    Error(String),
    /// The turn is over, well or not.
    Done,
}

enum Command {
    Ask(String, Box<Project>),
    Cancel,
}

pub struct Assistant {
    commands: mpsc::UnboundedSender<Command>,
    pub events: Receiver<Event>,
}

impl Assistant {
    /// `wake` is called when there is an event to read.
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        Self::with_client(Client::from_env, wake)
    }

    pub fn with_client(client: impl FnMut() -> Result<Client, ConfigError> + Send + 'static, wake: impl Fn() + Send + 'static) -> Self {
        let (commands, inbox) = mpsc::unbounded_channel();
        let (sender, events) = channel();
        std::thread::Builder::new()
            .name("assistant".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
                let out = Out(Box::new(move |event| {
                    let _ = sender.send(event);
                    wake();
                }));
                match runtime {
                    Ok(runtime) => runtime.block_on(run(inbox, out, client)),
                    Err(e) => out.send(Event::Error(e.to_string())),
                }
            })
            .expect("the system can start a thread");
        Assistant { commands, events }
    }

    pub fn ask(&self, text: &str, project: &Project) {
        let _ = self.commands.send(Command::Ask(text.into(), Box::new(project.clone())));
    }

    pub fn cancel(&self) {
        let _ = self.commands.send(Command::Cancel);
    }
}

/// Who does what is asked for.
struct Out(Box<dyn Fn(Event) + Send>);

impl Out {
    fn send(&self, event: Event) {
        self.0(event);
    }

    async fn snapshot(&self) -> Result<(Project, Takes), String> {
        let (reply, answer) = oneshot::channel();
        self.send(Event::Snapshot(reply));
        answer.await.map_err(|_| "the panel is closed".to_string())
    }
}

fn start() -> MessageCreateParams {
    let system = format!("{}{}{LIBRARY}{}", include_str!("prompt.md"), catalog::describe(), library::describe());
    let model = std::env::var("PRODIGEE_MODEL").unwrap_or_else(|_| MODEL.into());
    let mut params = MessageCreateParams::new(model, Vec::<BetaMessageParam>::new(), 64000)
        .system([BetaTextBlockParam::new(system).cache_control(BetaCacheControl::ephemeral())])
        .cache_control(BetaCacheControl::ephemeral())
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        // if the model declines a request by mistake, another one answers
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default)
        // a long conversation goes on from a summary of itself
        .add_beta("compact-2026-01-12")
        .context_management(BetaContextManagementConfig::new().add_edit(BetaCompact20260112Edit::new()));
    for tool in tools::all() {
        params = params.add_tool(tool);
    }
    params
}

async fn run(mut inbox: mpsc::UnboundedReceiver<Command>, out: Out, mut connect: impl FnMut() -> Result<Client, ConfigError>) {
    // the conversation only grows, and only with complete rounds, so that
    // a turn that is cancelled or fails leaves it valid
    let mut talk = start();
    let mut client = None;
    while let Some(command) = inbox.recv().await {
        let Command::Ask(text, project) = command else { continue };
        if client.is_none() {
            match connect() {
                Ok(c) => client = Some(c),
                Err(e) => {
                    out.send(Event::Error(no_credentials(&e.to_string())));
                    out.send(Event::Done);
                    continue;
                }
            }
        }
        let client = client.as_ref().expect("just connected");
        let turn = turn(client, &mut talk, &text, &project, &out);
        tokio::pin!(turn);
        loop {
            tokio::select! {
                result = &mut turn => {
                    if let Err(e) = result {
                        out.send(Event::Error(e));
                    }
                    break;
                }
                command = inbox.recv() => match command {
                    Some(Command::Ask(..)) => {} // the panel does not ask twice at once
                    Some(Command::Cancel) => break,
                    None => return,
                }
            }
        }
        out.send(Event::Done);
    }
}

async fn turn(client: &Client, talk: &mut MessageCreateParams, text: &str, project: &Project, out: &Out) -> Result<(), String> {
    let question = format!("<rack>\n{}\n</rack>\n\n{text}", rack(project));
    let mut next = talk.clone().add_message(BetaMessageParam::user(question));
    for _ in 0..MAX_ROUNDS {
        out.send(Event::Working("Thinking"));
        let mut stream = client.beta().messages().create_stream(&next).accumulate().await.map_err(explain)?;
        while let Some(event) = stream.try_next().await.map_err(|e| e.to_string())? {
            if let Some(text) = event.text_delta() {
                out.send(Event::Text(text.into()));
            }
        }
        let reply = clean(stream.final_message().await.map_err(|e| e.to_string())?);
        match &reply.stop_reason {
            Some(BetaStopReason::ToolUse) => {
                let mut results = Vec::new();
                for call in reply.tool_uses() {
                    results.push(run_tool(call, out).await);
                }
                next = next.add_message(reply).add_message(BetaMessageParam::user(results));
                *talk = next.clone();
            }
            Some(BetaStopReason::EndTurn) => {
                if !reply.content.is_empty() {
                    *talk = next.add_message(reply);
                }
                return Ok(());
            }
            // its calls can be incomplete: none is run and the round is forgotten
            Some(BetaStopReason::Refusal) => return Err("Claude declined to answer this one.".into()),
            // not even its summary fits: what was said is forgotten, and the rack is not
            Some(BetaStopReason::ModelContextWindowExceeded) => {
                *talk = start();
                return Err("The conversation was too long and starts anew. What was done stays in the rack: ask again.".into());
            }
            Some(BetaStopReason::MaxTokens) => return Err("The answer was too long and was cut off. Try asking for it in parts.".into()),
            other => return Err(format!("The answer stopped halfway ({other:?}).")),
        }
    }
    Err("Stopped after many steps without finishing. Ask it to go on if you like what you hear.".into())
}

/// Takes out what the API does not want back: empty texts, and the thoughts and
/// calls of a model that handed over to another.
fn clean(mut reply: BetaMessage) -> BetaMessage {
    let handover = reply.content.iter().rposition(|b| b.kind() == "fallback").unwrap_or(0);
    let mut at = 0;
    reply.content.retain(|block| {
        at += 1;
        match block {
            BetaContentBlock::Text(text) => !text.text.is_empty(),
            BetaContentBlock::Thinking(_) | BetaContentBlock::RedactedThinking(_) | BetaContentBlock::ToolUse(_) => at > handover,
            _ => true,
        }
    });
    reply
}

const LIBRARY: &str = "\n\nThese are the sounds of the library of recorded instruments, for the operation `library`:\n";

async fn run_tool(call: &BetaToolUseBlock, out: &Out) -> BetaToolResultBlockParam {
    match do_tool(&call.name, Given::Block(call), out).await {
        Ok(text) => call.result(text),
        Err(text) => call.error_result(text),
    }
}

/// What a tool is given: by the assistant, or by another program.
enum Given<'a> {
    Block(&'a BetaToolUseBlock),
    Json(serde_json::Value),
}

impl Given<'_> {
    fn parse_input<T: serde::de::DeserializeOwned>(self) -> Result<T, String> {
        match self {
            Given::Block(call) => call.parse_input().map_err(|e| e.to_string()),
            Given::Json(value) => serde_json::from_value(value).map_err(|e| e.to_string()),
        }
    }
}

/// One of the tools for another program: it waits until it is done, and `send`
/// gets what has to be done meanwhile.
pub fn call(name: &str, input: serde_json::Value, send: impl Fn(Event) + Send + 'static) -> Result<String, String> {
    let runtime = tokio::runtime::Builder::new_current_thread().build().map_err(|e| e.to_string())?;
    runtime.block_on(do_tool(name, Given::Json(input), &Out(Box::new(send))))
}

/// How to work here, for one that does not know it. The catalog is long, so the
/// ports and the parameters are only those of the kinds that are asked for.
pub fn guide(kinds: &[String]) -> Result<String, String> {
    if !kinds.is_empty() {
        let specs = kinds.iter().map(|k| catalog::spec(k).ok_or_else(|| format!("there is no kind `{k}`"))).collect::<Result<Vec<_>, _>>()?;
        return Ok(catalog::describe_these(specs.into_iter()));
    }
    let prompt = include_str!("prompt.md");
    let between = |a: &str, b: &str| prompt.split_once(a).and_then(|(_, rest)| rest.split_once(b)).map_or("", |(text, _)| text);
    // what is only so inside of the program
    let work = between("How to work:\n", "\nAnswer in").lines().filter(|l| !l.starts_with("- You cannot load files")).collect::<Vec<_>>().join("\n");
    let mut out = format!(
        "prodigee is a rack of instruments, effects and players with a desk and a sequencer. `get_rack` tells its state: the person can change it at any moment, so ask again before editing after a while.\n\nHow to work:\n{work}\n- `import` puts files of sound in audio tracks; the takes that it makes can go to `prism`, `sampler`, `slicer`, `pads` and `space`, with `sample` or `zones`.\n\nFacts of the format:\n{}\nThese are the kinds of module. Ask `guide` with `kinds` for the ports, parameters and presets of those that you are going to add, connect or set:\n",
        between("Facts of the format:\n", "These are the kinds")
    );
    for s in catalog::CATALOG.iter() {
        let first = s.about.split_once(". ").map_or(s.about, |(first, _)| first);
        out += &format!("- {}: {first}\n", s.kind);
    }
    out += LIBRARY;
    out += &library::describe();
    Ok(out)
}

async fn do_tool(name: &str, call: Given<'_>, out: &Out) -> Result<String, String> {
    match name {
        "edit_rack" => edit(call, out).await,
        "listen" => match call.parse_input::<tools::ListenInput>() {
            Ok(input) => hear(input.from_bar, input.bars, out).await,
            Err(e) => Err(e.to_string()),
        },
        "find_key" => match call.parse_input::<tools::FindInput>() {
            Ok(input) => find_key(input, out).await,
            Err(e) => Err(e.to_string()),
        },
        "match_tone" => match call.parse_input::<tools::MatchInput>() {
            Ok(input) => match_tone(input, out).await,
            Err(e) => Err(e.to_string()),
        },
        "finish_mix" => match call.parse_input::<tools::FinishInput>() {
            Ok(input) => finish_mix(input, out).await,
            Err(e) => Err(e.to_string()),
        },
        "tune_audio" => match call.parse_input::<tools::TuneInput>() {
            Ok(input) => tune_audio(input, out).await,
            Err(e) => Err(e.to_string()),
        },
        "plugins" => match call.parse_input::<tools::PluginsInput>() {
            Ok(input) => Ok(plugins(&input.words)),
            Err(e) => Err(e.to_string()),
        },
        "get_rack" => out.snapshot().await.map(|(p, _)| rack(&p)),
        name => Err(format!("there is no tool `{name}`")),
    }
}

async fn edit(call: Given<'_>, out: &Out) -> Result<String, String> {
    let input = call.parse_input::<tools::EditInput>().map_err(|e| format!("{e}. Nothing was changed"))?;
    let (reply, answer) = oneshot::channel();
    let sung: Vec<_> = input.ops.iter().filter_map(|op| if let Op::Sing { id, clip, text } = op { Some((id.clone(), *clip, text.clone())) } else { None }).collect();
    out.send(Event::Edit { summary: input.summary, ops: input.ops, reply });
    answer.await.map_err(|_| "the panel is closed".to_string())??;
    let mut said = String::from("Done.");
    if !sung.is_empty() {
        let (project, _) = out.snapshot().await?;
        for (id, clip, text) in sung {
            match project.spare_syllables(&id, clip, &text) {
                Some(n) if n > 0 => said += &format!(" The last {n} syllables of clip {clip} of `{id}` have no note, and are not sung: more notes, or less words."),
                Some(n) if n < 0 => said += &format!(" The last {} notes of clip {clip} of `{id}` have no syllable.", -n),
                _ => {}
            }
        }
    }
    Ok(said)
}

async fn match_tone(input: tools::MatchInput, out: &Out) -> Result<String, String> {
    out.send(Event::Working("Listening"));
    let (project, takes) = out.snapshot().await?;
    let summary = format!("Give {} the balance of {}", input.id, input.reference);
    let ops = tokio::task::spawn_blocking(move || prodigee_core::tone::ops_to_match(&project, &takes, &input.id, &input.reference, input.bands.clamp(1, 16))).await.map_err(|e| e.to_string())??;
    let (reply, answer) = oneshot::channel();
    out.send(Event::Edit { summary, ops, reply });
    answer.await.map_err(|_| "the panel is closed".to_string())??;
    out.snapshot().await.map(|(p, _)| rack(&p))
}

async fn finish_mix(input: tools::FinishInput, out: &Out) -> Result<String, String> {
    out.send(Event::Working("Listening"));
    let (project, takes) = out.snapshot().await?;
    let summary = format!("Finish the song at {} LUFS", input.lufs);
    let ops = tokio::task::spawn_blocking(move || prodigee_core::modules::finisher::ops_to_finish(&project, &takes, &input.id, input.lufs)).await.map_err(|e| e.to_string())??;
    let (reply, answer) = oneshot::channel();
    out.send(Event::Edit { summary, ops, reply });
    answer.await.map_err(|_| "the panel is closed".to_string())??;
    out.snapshot().await.map(|(p, _)| rack(&p))
}

const KEYS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// What is sung in a clip, and the same clip with its notes in other places if
/// that was asked for.
fn tuned(project: &Project, takes: &Takes, input: &tools::TuneInput) -> Result<(String, Option<(Take, Shape)>), String> {
    use std::fmt::Write;
    let clip = project.module(&input.id).ok_or(format!("there is no `{}`", input.id))?.clip(input.clip).ok_or(format!("{} has no clip {}", input.id, input.clip))?;
    let Content::Audio(sound) = &clip.content else { return Err("that clip has notes, and not a recording".into()) };
    let numbers = [Some(input.strength), input.straight, input.grid, input.semitones, input.drift, input.vibrato, input.throat, input.level];
    if numbers.iter().flatten().any(|x| !x.is_finite()) || input.grid.is_some_and(|g| !(0.1..=64.0).contains(&g)) {
        return Err("a number cannot be: the grid goes from 0.1 to 64 steps".into());
    }
    let source = sound.shape.as_ref().map_or(&sound.take, |s| &s.take);
    let take = takes.get(source).ok_or("its sound is not in the project")?;
    let melody = Melody::of(take);
    let old = sound.shape.as_deref();
    let is = old.map_or_else(|| melody.kind(), |s| s.kind());
    let kind = input.several.map_or(is, |several| if several { Kind::Several } else { Kind::Voice });
    let hits = kind == Kind::Hits;
    let mut pieces = melody.pieces(old, kind);
    let time = Time { project, start: clip.start, offset: sound.offset };
    let end = time.second(clip.inside());
    // those that are heard in this clip, which is how they are counted
    let here: Vec<usize> = (0..pieces.len()).filter(|i| pieces[*i].end > sound.offset + 0.002 && pieces[*i].start < end - 0.002).collect();
    let which: Vec<usize> = match &input.notes {
        Some(some) => some.iter().map(|n| n.checked_sub(1).and_then(|n| here.get(n)).copied().ok_or(format!("there is no note {n}: it has {}", here.len()))).collect::<Result<_, _>>()?,
        None => here.clone(),
    };
    let before = pieces.clone();
    let much = input.strength.clamp(0.0, 1.0);
    let voice = [input.straight, input.drift, input.vibrato, input.throat];
    if hits && (input.scale.is_some() || input.semitones.is_some() || voice.iter().any(Option::is_some)) {
        return Err("it has no notes, so only its time and its level can change".into());
    }
    if kind == Kind::Several && voice.iter().any(Option::is_some) {
        return Err("several notes sound at once: `straight`, `drift`, `vibrato` and `throat` are for one voice".into());
    }
    if let Some(semitones) = input.semitones {
        which.iter().for_each(|i| pieces[*i].pitch = (pieces[*i].pitch + semitones).clamp(-24.0, 24.0));
    }
    if input.scale.is_some() || input.root.is_some() {
        let scale = input.scale.as_deref().unwrap_or("chromatic");
        let mask = SCALES.iter().position(|s| *s == scale).and_then(|i| MASKS.get(i)).ok_or(format!("there is no scale `{scale}`"))?;
        let root = input.root.as_deref().unwrap_or("C");
        let root = KEYS.iter().position(|k| *k == root).ok_or(format!("`{root}` is not a key"))?;
        tune(&mut pieces, &melody, &which, root as u8, *mask, much);
    }
    if let Some(straight) = input.straight {
        which.iter().for_each(|i| pieces[*i].flat = straight.clamp(0.0, 1.0));
    }
    for i in &which {
        let p = &mut pieces[*i];
        for (new, at, low, high) in [(input.drift, &mut p.drift, 0.0, 1.0), (input.vibrato, &mut p.vibrato, -1.0, 3.0), (input.throat, &mut p.formant, -12.0, 12.0), (input.level, &mut p.gain, -60.0, 24.0)] {
            if let Some(new) = new {
                *at = new.clamp(low, high);
            }
        }
    }
    if let Some(grid) = input.grid {
        to_grid(&mut pieces, &which, grid, much, kind, &time, take.seconds());
    }
    let mut text = format!("{} {}, as number:step of the clip:length in steps{}\n", here.len(), match kind { Kind::Hits => "hits, in what has no notes", Kind::Several => "notes, several at once", Kind::Voice => "notes" }, if hits { "" } else { ":key and cents off it" });
    for (n, i) in here.iter().enumerate() {
        let p: Piece = pieces[*i];
        let _ = write!(text, "{}:{:.2}:{:.2}", n + 1, time.step(p.start), time.step(p.end) - time.step(p.start));
        if let Some(is) = melody.sounds(&p).filter(|_| !hits) {
            let key = is.round() as i32;
            let _ = write!(text, ":{key} {}{} {:+.0}", KEYS[key.rem_euclid(12) as usize], key.div_euclid(12) - 1, (is - key as f32) * 100.0);
        }
        text.push('\n');
    }
    if pieces == before {
        return Ok((text, None));
    }
    let mut shape = Shape::new(source.clone(), kind, pieces);
    shape.tidy(take.seconds());
    Ok((text, Some((take.shaped(&melody, &shape), shape))))
}

async fn tune_audio(input: tools::TuneInput, out: &Out) -> Result<String, String> {
    out.send(Event::Working("Listening"));
    let (project, takes) = out.snapshot().await?;
    let (id, clip) = (input.id.clone(), input.clip);
    let (then, now) = (project.clone(), takes);
    let (text, new) = tokio::task::spawn_blocking(move || tuned(&then, &now, &input)).await.map_err(|e| e.to_string())??;
    let Some((take, shape)) = new else { return Ok(text) };
    let content = |p: &Project| p.module(&id).and_then(|m| m.clip(clip)).map(|c| (c.start, c.content.clone()));
    let was = content(&project);
    let Some((_, Content::Audio(sound))) = &was else { return Err("the clip is no longer there".into()) };
    // the person goes on working meanwhile
    if content(&out.snapshot().await?.0) != was {
        return Err("the person changed that clip meanwhile: look at it again".into());
    }
    let (reply, answer) = oneshot::channel();
    out.send(Event::Take { take, reply });
    let take = answer.await.map_err(|_| "the panel is closed".to_string())?;
    let audio = prodigee_core::project::Sound { take, shape: Some(Box::new(shape)), ..sound.clone() };
    let ops = vec![Op::Clip { id: id.clone(), clip, start: None, len: None, cycle: None, notes: None, audio: Some(audio) }];
    let (reply, answer) = oneshot::channel();
    out.send(Event::Edit { summary: format!("Tune a clip of {id}"), ops, reply });
    answer.await.map_err(|_| "the panel is closed".to_string())??;
    Ok(format!("Done. Now it has {text}"))
}

async fn find_key(input: tools::FindInput, out: &Out) -> Result<String, String> {
    let bars = input.bars.unwrap_or(16.0);
    if !(bars.is_finite() && input.from_bar.is_finite()) {
        return Err("that is not a number of bars".into());
    }
    out.send(Event::Working("Listening"));
    let (project, takes) = out.snapshot().await?;
    let heard = tokio::task::spawn_blocking(move || match &input.id {
        Some(id) => Hearing::of_clip(&project, &takes, id, input.clip.unwrap_or(1)),
        None => Ok(Hearing::of_song(&project, &takes, (input.from_bar.clamp(1.0, 5000.0) - 1.0) * 16.0, bars.clamp(2.0, 128.0) * 16.0)),
    }).await.map_err(|e| e.to_string())??;
    let chords: Vec<String> = heard.chords.iter().take(200).map(|c| format!("{:.2}-{:.2} {}", c.from, c.to, c.name())).collect();
    Ok(format!("{}\nIn seconds: {}", heard.said(), chords.join(", ")))
}

async fn hear(from_bar: f32, bars: f32, out: &Out) -> Result<String, String> {
    if !(bars.is_finite() && from_bar.is_finite()) {
        return Err("that is not a number of bars".into());
    }
    out.send(Event::Working("Listening"));
    let (project, takes) = out.snapshot().await?;
    let heard = tokio::task::spawn_blocking(move || listen(&project, &takes, from_bar, bars)).await.map_err(|e| e.to_string())?;
    serde_json::to_string(&heard).map_err(|e| e.to_string())
}

fn points(points: &[Point]) -> String {
    // a long recording says little point by point
    let every = points.len().div_ceil(60).max(1);
    let list: Vec<_> = points.iter().step_by(every).map(|p| format!("{}:{}", p.step, (p.value * 1000.0).round() / 1000.0)).collect();
    format!("{}{}", list.join(" "), if every > 1 { format!(" (one of each {every} points)") } else { String::new() })
}

/// Those that have all of these words.
fn plugins(words: &str) -> String {
    let says = |s: &catalog::Spec| format!("{} {} {}", s.title, s.about, s.kind).to_lowercase();
    let words: Vec<String> = words.to_lowercase().split_whitespace().map(str::to_string).collect();
    let mut all = catalog::plugins();
    all.retain(|s| words.iter().all(|w| says(s).contains(w)));
    all.sort_by_key(|s| s.title.to_lowercase());
    match all[..] {
        [] => "There are none like that in this computer.".into(),
        [one] => catalog::describe_these(std::iter::once(one)),
        _ => {
            let list: Vec<_> = all.iter().take(300).map(|s| format!("{}: {}. {}, {} parameters{}", s.kind, s.title, s.about, s.params.len(), if s.player() { ", goes before an instrument" } else { "" })).collect();
            format!("{}{}", list.join("\n"), if all.len() > 300 { "\n…and more: say some word" } else { "" })
        }
    }
}

/// The clips of a track and the knobs that move with them.
fn track(out: &mut String, clips: &[Clip], lanes: &BTreeMap<String, Vec<Point>>) {
    use std::fmt::Write;
    for (key, lane) in lanes {
        let _ = writeln!(out, "  the song moves {key}: {}", points(lane));
    }
    for c in clips {
        let _ = write!(out, "  clip {}: start {}, len {}", c.clip, c.start, c.len);
        if let Some(cycle) = c.cycle {
            let _ = write!(out, ", cycle {cycle}");
        }
        if let Some(name) = &c.name {
            let _ = write!(out, ", called {name:?}");
        }
        if c.mute {
            out.push_str(", muted");
        }
        match &c.content {
            Content::Notes(notes) => {
                out.push_str(", notes as step:pitch:len:vel");
                for n in notes {
                    let _ = write!(out, " {}:{}:{}:{}", n.step, n.pitch, n.len, n.vel);
                }
                let said = prodigee_core::project::said(notes);
                if !said.is_empty() {
                    let _ = write!(out, ", sings {said:?}");
                }
            }
            Content::Audio(s) => {
                let _ = write!(out, ", recorded sound {}", s.take);
                if s.shape.as_ref().is_some_and(|s| s.changed()) {
                    out.push_str(" (its notes were moved)");
                }
                if s.versions.len() > 1 {
                    let _ = write!(out, " (one of {} versions, which the person chooses)", s.versions.len());
                }
            }
        }
        out.push('\n');
    }
}

/// The project in few words: parameters only where they are not the default.
fn rack(project: &Project) -> String {
    use std::fmt::Write;
    let mut out = format!("tempo {}, swing {}, loop {} from step {} to {}, the song ends at step {}\n", project.tempo, project.swing, if project.looping.on { "on" } else { "off" }, project.looping.start, project.looping.end, project.end());
    if let Some(b) = project.viewing() {
        let _ = writeln!(out, "the person is looking at block {}: the tracks have its clips, and not those of the song", b.block);
    }
    if !project.tempos.is_empty() {
        let _ = writeln!(out, "tempos: {}", points(&project.tempos));
    }
    for m in &project.meters {
        let _ = writeln!(out, "bars of {}/{} from step {}", m.beats, m.unit, m.step);
    }
    for m in &project.markers {
        let _ = writeln!(out, "{:?} starts at step {}", m.name, m.step);
    }
    for m in &project.modules {
        let _ = write!(out, "{} ({})", m.id, m.kind);
        if let Some(name) = &m.name {
            let _ = write!(out, " called {name:?}");
        }
        if m.groove != Default::default() {
            let g = &m.groove;
            let _ = write!(out, " groove swing {:?} late {} loose {} accent {}", g.swing, g.late, g.loose, g.accent);
        }
        if let Some(name) = m.preset() {
            let _ = write!(out, " preset {name:?}:");
        }
        if let Some(to) = &m.route {
            let _ = write!(out, " goes to {to}");
        }
        if let Some(plugin) = &m.plugin {
            let _ = write!(out, " plugin {:?}", plugin.name);
        }
        if let Some(take) = &m.sample {
            let _ = write!(out, " sample {take:?}");
        }
        // those of the library are too many to be told one by one
        let known = library::of(m);
        if let Some(sound) = known {
            let _ = write!(out, " library sound {:?} ({} samples)", sound.key, m.zones.len());
        }
        for z in m.zones.iter().filter(|_| known.is_none()) {
            let _ = write!(out, " zone {:?} root {} keys {}-{}", z.take, z.root, z.low, z.high);
            if !z.slices.is_empty() {
                let _ = write!(out, " in {} slices", z.slices.len());
            }
        }
        for p in m.spec().params.iter().filter(|p| m.get(p) != p.default) {
            let value = match p.scale {
                catalog::Scale::Choice(_) => p.show(m.get(p)),
                _ => format!("{}", (m.get(p) * 1000.0).round() / 1000.0),
            };
            // the keys of a plugin say nothing
            let _ = if m.plugin.is_some() { write!(out, " {} ({})={value}", p.key, p.label) } else { write!(out, " {}={value}", p.key) };
        }
        out.push('\n');
        track(&mut out, &m.clips, &m.lanes);
    }
    for b in &project.blocks {
        let shown = project.viewing() == Some(b);
        let _ = writeln!(out, "block {} ({:?}): {} steps{}", b.block, b.title(), b.len, if shown { ", its clips are those of the tracks above" } else { "" });
        for (id, strip) in &b.tracks {
            let _ = writeln!(out, " in {id}:");
            track(&mut out, &strip.clips, &strip.lanes);
        }
    }
    for p in &project.placed {
        let _ = write!(out, "place {}: block {}, start {}, len {}, offset {}", p.place, p.block, p.start, p.len, p.offset);
        out.push_str(&if p.mute.is_empty() { "\n".into() } else { format!(", without {}\n", p.mute.join(" ")) });
    }
    if project.blocks_off {
        out.push_str("the blocks are silenced\n");
    }
    for l in &project.links {
        let _ = writeln!(out, "{} of {} moves {} of {} from {} to {}", l.param, l.id, l.key, l.to, l.low, l.high);
    }
    for c in &project.cables {
        let _ = writeln!(out, "{} -> {}", c.from, c.to);
    }
    out
}

fn no_credentials(detail: &str) -> String {
    format!(
        "I cannot reach Claude: there are no credentials. Run `ant auth login`, or start prodigee with ANTHROPIC_API_KEY set. The rest of the rack works without it.\n({detail})"
    )
}

fn explain(error: CallError) -> String {
    match &error {
        CallError::Api(e) => match e.kind() {
            ApiErrorKind::Authentication => no_credentials(&error.to_string()),
            ApiErrorKind::RateLimit => "Too many requests for now. Wait a little and try again.".into(),
            ApiErrorKind::Overloaded => "Claude is overloaded right now. Try again in a moment.".into(),
            _ => error.to_string(),
        },
        _ => error.to_string(),
    }
}

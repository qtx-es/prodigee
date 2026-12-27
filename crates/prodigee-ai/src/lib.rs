//! Claude at the rack. It runs in its own thread; it never touches the project,
//! but asks the panel to do it with the same operations that a person uses.

mod tools;

use anthropic::error::{ApiErrorKind, CallError};
use anthropic::types::beta::messages::{
    BetaCacheControl, BetaContentBlock, BetaEffortLevel, BetaFallbacksParam, BetaMessage, BetaMessageParam, BetaOutputConfig, BetaStopReason, BetaTextBlockParam,
    BetaToolResultBlockParam, BetaToolUseBlock, MessageCreateParams,
};
use anthropic::{Client, ConfigError};
use prodigee_core::analysis::listen;
use prodigee_core::catalog;
use prodigee_core::ops::Op;
use prodigee_core::project::{Content, Project};
use prodigee_core::take::Takes;
use std::sync::mpsc::{Receiver, Sender, channel};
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
                let out = Out { sender, wake: Box::new(wake) };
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

struct Out {
    sender: Sender<Event>,
    wake: Box<dyn Fn() + Send>,
}

impl Out {
    fn send(&self, event: Event) {
        let _ = self.sender.send(event);
        (self.wake)();
    }

    async fn snapshot(&self) -> Result<(Project, Takes), String> {
        let (reply, answer) = oneshot::channel();
        self.send(Event::Snapshot(reply));
        answer.await.map_err(|_| "the panel is closed".to_string())
    }
}

fn start() -> MessageCreateParams {
    let system = format!("{}{}", include_str!("prompt.md"), catalog::describe());
    let model = std::env::var("PRODIGEE_MODEL").unwrap_or_else(|_| MODEL.into());
    let mut params = MessageCreateParams::new(model, Vec::<BetaMessageParam>::new(), 64000)
        .system([BetaTextBlockParam::new(system).cache_control(BetaCacheControl::ephemeral())])
        .cache_control(BetaCacheControl::ephemeral())
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        // if the model declines a request by mistake, another one answers
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);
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

async fn run_tool(call: &BetaToolUseBlock, out: &Out) -> BetaToolResultBlockParam {
    let result = match call.name.as_str() {
        "edit_rack" => edit(call, out).await,
        "listen" => match call.parse_input::<tools::ListenInput>() {
            Ok(input) => hear(input.from_bar, input.bars, out).await,
            Err(e) => Err(e.to_string()),
        },
        "match_tone" => match call.parse_input::<tools::MatchInput>() {
            Ok(input) => match_tone(input, out).await,
            Err(e) => Err(e.to_string()),
        },
        "get_rack" => out.snapshot().await.map(|(p, _)| rack(&p)),
        name => Err(format!("there is no tool `{name}`")),
    };
    match result {
        Ok(text) => call.result(text),
        Err(text) => call.error_result(text),
    }
}

async fn edit(call: &BetaToolUseBlock, out: &Out) -> Result<String, String> {
    let input = call.parse_input::<tools::EditInput>().map_err(|e| format!("{e}. Nothing was changed"))?;
    let (reply, answer) = oneshot::channel();
    out.send(Event::Edit { summary: input.summary, ops: input.ops, reply });
    answer.await.map_err(|_| "the panel is closed".to_string())??;
    Ok("Done.".into())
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

async fn hear(from_bar: f32, bars: f32, out: &Out) -> Result<String, String> {
    if !(bars.is_finite() && from_bar.is_finite()) {
        return Err("that is not a number of bars".into());
    }
    out.send(Event::Working("Listening"));
    let (project, takes) = out.snapshot().await?;
    let heard = tokio::task::spawn_blocking(move || listen(&project, &takes, from_bar, bars)).await.map_err(|e| e.to_string())?;
    serde_json::to_string(&heard).map_err(|e| e.to_string())
}

/// The project in few words: parameters only where they are not the default.
fn rack(project: &Project) -> String {
    use std::fmt::Write;
    let mut out = format!("tempo {}, swing {}, loop {} from step {} to {}, the song ends at step {}\n", project.tempo, project.swing, if project.looping.on { "on" } else { "off" }, project.looping.start, project.looping.end, project.end());
    for m in &project.modules {
        let _ = write!(out, "{} ({})", m.id, m.kind);
        if let Some(name) = m.preset() {
            let _ = write!(out, " preset {name:?}:");
        }
        if let Some(take) = &m.sample {
            let _ = write!(out, " sample {take:?}");
        }
        for p in m.spec().params.iter().filter(|p| m.get(p) != p.default) {
            let value = match p.scale {
                catalog::Scale::Choice(_) => p.show(m.get(p)),
                _ => format!("{}", (m.get(p) * 1000.0).round() / 1000.0),
            };
            let _ = write!(out, " {}={value}", p.key);
        }
        out.push('\n');
        for c in &m.clips {
            let _ = write!(out, "  clip {}: start {}, len {}", c.clip, c.start, c.len);
            if let Some(cycle) = c.cycle {
                let _ = write!(out, ", cycle {cycle}");
            }
            match &c.content {
                Content::Notes(notes) => {
                    out.push_str(", notes as step:pitch:len:vel");
                    for n in notes {
                        let _ = write!(out, " {}:{}:{}:{}", n.step, n.pitch, n.len, n.vel);
                    }
                }
                Content::Audio(s) => {
                    let _ = write!(out, ", recorded sound {}", s.take);
                }
            }
            out.push('\n');
        }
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

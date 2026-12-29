#![recursion_limit = "256"]
//! What other programs can do in a song, as tools of the Model Context Protocol:
//! what each one is given, what it does and what it answers. They never touch the
//! project, but ask who has it to do it, with the same operations that a person uses.

mod tools;

pub use tools::{Tool, listed};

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
use serde_json::Value;
use tokio::sync::oneshot;

/// What a tool needs of who has the project.
pub enum Event {
    /// To be applied as one step of undo; the answer goes back.
    Edit { summary: String, ops: Vec<Op>, reply: oneshot::Sender<Result<(), String>> },
    /// A new sound for the project; its name goes back.
    Take { take: Take, reply: oneshot::Sender<String> },
    /// It needs the project as it is now.
    Snapshot(oneshot::Sender<(Project, Takes)>),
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

const LIBRARY: &str = "\n\nThese are the sounds of the library of recorded instruments, for the operation `library`:\n";

fn read<T: serde::de::DeserializeOwned>(input: Value) -> Result<T, String> {
    serde_json::from_value(input).map_err(|e| e.to_string())
}

/// Does one of them: it waits until it is done, and `send`
/// gets what has to be done meanwhile.
pub fn call(name: &str, input: Value, send: impl Fn(Event) + Send + 'static) -> Result<String, String> {
    let runtime = tokio::runtime::Builder::new_current_thread().build().map_err(|e| e.to_string())?;
    runtime.block_on(do_tool(name, input, &Out(Box::new(send))))
}

/// How to work here, for one that does not know it. The catalog is long, so the
/// ports and the parameters are only those of the kinds that are asked for.
pub fn guide(kinds: &[String]) -> Result<String, String> {
    if !kinds.is_empty() {
        let specs = kinds.iter().map(|k| catalog::spec(k).ok_or_else(|| format!("there is no kind `{k}`"))).collect::<Result<Vec<_>, _>>()?;
        return Ok(catalog::describe_these(specs.into_iter()));
    }
    let mut out = include_str!("guide.md").to_string();
    for s in catalog::CATALOG.iter() {
        let first = s.about.split_once(". ").map_or(s.about, |(first, _)| first);
        out += &format!("- {}: {first}\n", s.kind);
    }
    out += LIBRARY;
    out += &library::describe();
    Ok(out)
}

async fn do_tool(name: &str, input: Value, out: &Out) -> Result<String, String> {
    match name {
        "edit_rack" => edit(input, out).await,
        "listen" => {
            let input = read::<tools::ListenInput>(input)?;
            hear(input.from_bar, input.bars, out).await
        }
        "find_key" => find_key(read::<tools::FindInput>(input)?, out).await,
        "match_tone" => match_tone(read::<tools::MatchInput>(input)?, out).await,
        "finish_mix" => finish_mix(read::<tools::FinishInput>(input)?, out).await,
        "tune_audio" => tune_audio(read::<tools::TuneInput>(input)?, out).await,
        "plugins" => Ok(plugins(&read::<tools::PluginsInput>(input)?.words)),
        "get_rack" => out.snapshot().await.map(|(p, _)| rack(&p)),
        name => Err(format!("there is no tool `{name}`")),
    }
}

async fn edit(input: Value, out: &Out) -> Result<String, String> {
    let input = read::<tools::EditInput>(input).map_err(|e| format!("{e}. Nothing was changed"))?;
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
    let (project, takes) = out.snapshot().await?;
    let summary = format!("Give {} the balance of {}", input.id, input.reference);
    let ops = tokio::task::spawn_blocking(move || prodigee_core::tone::ops_to_match(&project, &takes, &input.id, &input.reference, input.bands.clamp(1, 16))).await.map_err(|e| e.to_string())??;
    let (reply, answer) = oneshot::channel();
    out.send(Event::Edit { summary, ops, reply });
    answer.await.map_err(|_| "the panel is closed".to_string())??;
    out.snapshot().await.map(|(p, _)| rack(&p))
}

async fn finish_mix(input: tools::FinishInput, out: &Out) -> Result<String, String> {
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

//! The files of a mix with loudspeakers around: a WAV with all of them, and a
//! master of a bed and objects, which is a WAV that also says where each sound
//! is along the time (the Audio Definition Model of ITU BS.2076, with the
//! profile that the tools for Atmos read).

use crate::analysis::Loudness;
use crate::crew::Crew;
use crate::dsp::{Dry, Noise, db};
use crate::engine::{BLOCK, Engine, Message, Plan};
use crate::modules::channel::{SOURCE, Spot};
use crate::project::{Loop, OUT, Project};
use crate::surround;
use crate::take::Takes;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

pub const RATE: u32 = 48_000;
/// Seconds that the last echoes have.
const TAIL: f64 = 2.5;
const CEILING: f64 = 0.966;
/// The format of the bed of an Atmos master: 7.1.2.
const BED: usize = 4;
/// Blocks between two looks at where the objects are: 11 ms.
const LOOK: usize = 8;

/// What came out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exported {
    pub tracks: usize,
    pub lufs: f64,
    pub peak_db: f64,
    /// Turned down so that nothing goes over the top.
    pub down_db: f64,
}

/// The song playing from its start, without the loop.
fn start(project: &Project, takes: &Takes) -> Result<(Engine, usize, usize), String> {
    let end = project.end();
    if end <= 0.0 {
        return Err("the song is empty".into());
    }
    let sr = RATE as f64;
    let mut engine = Engine::new(Box::new(Plan::new(project, takes, sr, |_| Default::default())), sr);
    engine.crew = Some(Crew::of_this_computer(|| {}));
    engine.handle(Message::Loop(Loop::default()));
    engine.handle(Message::Seek(0.0));
    engine.handle(Message::Play);
    let song = (project.time().seconds(end as f64) * sr / BLOCK as f64).ceil() as usize;
    Ok((engine, song, song + (TAIL * sr / BLOCK as f64).ceil() as usize))
}

/// Frames that are written down as they come and read again when their gain and
/// how many there are is known.
struct Draft<'a> {
    path: &'a Path,
    out: BufWriter<File>,
    tracks: usize,
    frames: u64,
    peak: f64,
}

impl<'a> Draft<'a> {
    fn new(path: &'a Path, tracks: usize) -> Result<Self, String> {
        let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Draft { path, out: BufWriter::with_capacity(1 << 20, file), tracks, frames: 0, peak: 0.0 })
    }

    fn push(&mut self, frame: &[f64]) -> std::io::Result<()> {
        for x in frame {
            self.peak = self.peak.max(x.abs());
            self.out.write_all(&(*x as f32).to_le_bytes())?;
        }
        self.frames += 1;
        Ok(())
    }

    /// The WAV, of 24 bits. `more`: other parts after the sound.
    fn finish(mut self, to: &Path, mask: Option<u32>, more: &[(&[u8; 4], Vec<u8>)]) -> std::io::Result<f64> {
        self.out.flush()?;
        let gain = (CEILING / self.peak.max(CEILING)).min(1.0);
        let frame = self.tracks as u32 * 3;
        let size = self.frames * frame as u64;
        let mut head = Vec::new();
        let fmt = |out: &mut Vec<u8>| {
            out.extend(b"fmt ");
            out.extend(if mask.is_some() { 40u32 } else { 16 }.to_le_bytes());
            out.extend(if mask.is_some() { 0xfffeu16 } else { 1 }.to_le_bytes());
            out.extend((self.tracks as u16).to_le_bytes());
            out.extend(RATE.to_le_bytes());
            out.extend((RATE * frame).to_le_bytes());
            out.extend((frame as u16).to_le_bytes());
            out.extend(24u16.to_le_bytes());
            if let Some(mask) = mask {
                out.extend(22u16.to_le_bytes());
                out.extend(24u16.to_le_bytes());
                out.extend(mask.to_le_bytes());
                out.extend([1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
            }
        };
        let rest: u64 = more.iter().map(|(_, d)| 8 + d.len() as u64 + d.len() as u64 % 2).sum();
        let whole = 4 + if mask.is_some() { 48 } else { 24 } + 8 + size + size % 2 + rest;
        // over 4 GB the sizes go apart, in 64 bits
        let big = whole + 36 > u32::MAX as u64;
        head.extend(if big { b"RF64" } else { b"RIFF" });
        head.extend(if big { u32::MAX } else { whole as u32 }.to_le_bytes());
        head.extend(b"WAVE");
        if big {
            head.extend(b"ds64");
            head.extend(28u32.to_le_bytes());
            head.extend((whole + 36).to_le_bytes());
            head.extend(size.to_le_bytes());
            head.extend(self.frames.to_le_bytes());
            head.extend(0u32.to_le_bytes());
        }
        fmt(&mut head);
        head.extend(b"data");
        head.extend(if big { u32::MAX } else { size as u32 }.to_le_bytes());
        let mut out = BufWriter::with_capacity(1 << 20, File::create(to)?);
        out.write_all(&head)?;
        let mut from = BufReader::with_capacity(1 << 20, File::open(self.path)?);
        let mut noise = Noise::new(0x5eed);
        let mut line = vec![0u8; self.tracks * 4];
        for _ in 0..self.frames {
            from.read_exact(&mut line)?;
            for x in line.as_chunks::<4>().0 {
                let x = f32::from_le_bytes(*x) as f64 * gain;
                let dither = (noise.tick() + noise.tick()) * 0.5;
                let whole = if x == 0.0 { 0 } else { (x * 8_388_607.0 + dither).round().clamp(-8_388_608.0, 8_388_607.0) as i32 };
                out.write_all(&whole.to_le_bytes()[..3])?;
            }
        }
        if size % 2 == 1 {
            out.write_all(&[0])?;
        }
        for (name, data) in more {
            out.write_all(*name)?;
            out.write_all(&(data.len() as u32).to_le_bytes())?;
            out.write_all(data)?;
            if data.len() % 2 == 1 {
                out.write_all(&[0])?;
            }
        }
        out.flush()?;
        Ok(gain)
    }
}

/// Runs `work` with a file for its draft next to the one that is asked, and
/// leaves nothing behind.
fn with_draft<T>(path: &Path, work: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    let draft = path.with_file_name(name);
    let done = work(&draft);
    let _ = std::fs::remove_file(&draft);
    done
}

fn wrong(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// The mix in all the loudspeakers of the format of the desk, in the order of a
/// WAV.
pub fn speakers(project: &Project, takes: &Takes, path: &Path) -> Result<Exported, String> {
    let format = project.module(OUT).and_then(|m| Some(m.get(m.spec().param("format")?))).unwrap_or(0.0) as usize;
    let list = surround::speakers(format);
    if format == 0 {
        return Err("the desk is in stereo: choose another format in the master".into());
    }
    let (mut engine, song, all) = start(project, takes)?;
    let mask = list.iter().fold(0, |m, s| m | s.bit);
    let late = engine.latency();
    with_draft(path, |draft| {
        let mut draft = Draft::new(draft, list.len())?;
        let mut loud = Loudness::new(RATE as f64, &list.iter().map(|s| weight(format, s.feed)).collect::<Vec<_>>());
        let mut frame = vec![0.0; list.len()];
        let mut skip = late;
        for n in 0..all + late.div_ceil(BLOCK) {
            if n == song {
                engine.handle(Message::Stop);
            }
            engine.step_block(|_, _| {});
            let feeds = feeds(&engine);
            for i in 0..BLOCK {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                for (to, s) in frame.iter_mut().zip(list) {
                    *to = if s.feed % 2 == 0 { feeds[s.feed / 2].l[i] } else { feeds[s.feed / 2].r[i] };
                }
                loud.push(&frame);
                draft.push(&frame).map_err(wrong(path))?;
            }
        }
        let peak = draft.peak;
        let gain = draft.finish(path, Some(mask), &[]).map_err(wrong(path))?;
        Ok(told(list.len(), loud.value(), peak, gain))
    })
}

fn told(tracks: usize, lufs: f64, peak: f64, gain: f64) -> Exported {
    let in_db = |x: f64| 20.0 * x.max(1e-9).log10();
    Exported { tracks, lufs: lufs + in_db(gain), peak_db: in_db(peak * gain), down_db: -in_db(gain) }
}

/// How much a loudspeaker counts in the loudness: those at the sides, more, and
/// the subwoofer, nothing.
fn weight(format: usize, feed: usize) -> f64 {
    match feed {
        surround::LFE => 0.0,
        4 | 5 if format > 0 => 1.41,
        _ => 1.0,
    }
}

fn feeds(engine: &Engine) -> &[crate::engine::Signal] {
    let outs = engine.outs(OUT).map_or(&[][..], |o| o.0);
    &outs[outs.len() - surround::PAIRS..]
}

/// Loudness of the mix in 5.1, which is where that of these masters is measured.
fn loudness(mut project: Project, takes: &Takes) -> Result<f64, String> {
    set(&mut project, "format", 1.0);
    set(&mut project, "comp_on", 0.0);
    let (mut engine, song, all) = start(&project, takes)?;
    let mut loud = Loudness::new(RATE as f64, &(0..6).map(|f| weight(1, f)).collect::<Vec<_>>());
    for n in 0..all {
        if n == song {
            engine.handle(Message::Stop);
        }
        engine.step_block(|_, _| {});
        let feeds = feeds(&engine);
        for i in 0..BLOCK {
            loud.push(&std::array::from_fn::<f64, 6, _>(|f| if f % 2 == 0 { feeds[f / 2].l[i] } else { feeds[f / 2].r[i] }));
        }
    }
    Ok(loud.value())
}

fn set(project: &mut Project, key: &str, value: f32) {
    if let Some(out) = project.modules.iter_mut().find(|m| m.id == OUT) {
        out.params.insert(key.into(), value);
        out.lanes.remove(key);
    }
}

/// Where an object is from a moment on.
#[derive(Clone, Copy, PartialEq)]
struct Event {
    at: u64,
    place: [f64; 4],
}

struct Object {
    id: String,
    name: String,
    /// The left or the right of its channel, or both together.
    side: Option<usize>,
    line: Dry,
    gain: f64,
    events: Vec<Event>,
    /// Blocks that its knobs go after those of the song.
    late: usize,
}

/// A master with the bed in 7.1.2 and an object for each side of the channels
/// that go as one. The compressor and the limiter of the desk do not touch it.
pub fn atmos(project: &Project, takes: &Takes, path: &Path) -> Result<Exported, String> {
    let mut mix = project.clone();
    set(&mut mix, "format", BED as f32);
    set(&mut mix, "monitor", 0.0);
    set(&mut mix, "comp_on", 0.0);
    let (mut engine, song, all) = start(&mix, takes)?;
    if let Some(master) = engine.find(OUT) {
        engine.handle(Message::Listen { node: master, part: 1 });
    }
    let late = engine.latency();
    let mut objects = Vec::new();
    for m in mix.modules.iter().filter(|m| m.kind == "channel" && m.route.is_none()) {
        let get = |key: &str| m.spec().param(key).map_or(0.0, |p| m.get(p));
        if get("object") > 0.5 {
            continue;
        }
        let point = get("spread") <= 0.001 && !m.lanes.contains_key("spread");
        let title = m.name.clone().unwrap_or_else(|| m.id.strip_suffix("_ch").unwrap_or(&m.id).to_string());
        let behind = engine.behind(&m.id);
        for side in if point { vec![None] } else { vec![Some(0), Some(1)] } {
            let name = match side {
                None => title.clone(),
                Some(0) => format!("{title} L"),
                Some(_) => format!("{title} R"),
            };
            objects.push(Object { id: m.id.clone(), name, side, line: Dry::new((late - behind).max(1)), gain: 0.0, events: Vec::new(), late: behind / BLOCK });
        }
    }
    if objects.len() > 118 {
        return Err(format!("there are {} objects, and a master has room for 118: put some channels as bed", objects.len()));
    }
    let bed = surround::speakers(BED).len();
    let tracks = bed + objects.len();
    std::thread::scope(|scope| {
        let lufs = scope.spawn(|| loudness(project.clone(), takes));
        with_draft(path, |draft| {
            let mut draft = Draft::new(draft, tracks)?;
            let mut frame = vec![0.0; tracks];
            let mut block = vec![[0.0; BLOCK]; tracks];
            let mut skip = late;
            for n in 0..all + late.div_ceil(BLOCK) {
                if n == song {
                    engine.handle(Message::Stop);
                }
                engine.step_block(|_, _| {});
                let pairs = feeds(&engine);
                for (feed, to) in block[..bed].iter_mut().enumerate() {
                    *to = if feed % 2 == 0 { pairs[feed / 2].l } else { pairs[feed / 2].r };
                }
                let volume = db(engine.outs(OUT).map_or(0.0, |(_, p)| p[crate::modules::output::VOLUME]));
                for (o, to) in objects.iter_mut().zip(&mut block[bed..]) {
                    let Some((outs, p)) = engine.outs(&o.id) else { continue };
                    let source = &outs[outs.len() - crate::modules::channel::OUTS + SOURCE];
                    let spot = Spot::of(p);
                    let sides = surround::sides(spot.pan, spot.spread);
                    let (x, gain) = sides[o.side.unwrap_or(0)];
                    let gain = gain * volume;
                    let first = if n == 0 { gain } else { o.gain };
                    o.gain = gain;
                    for i in 0..BLOCK {
                        let g = first + (gain - first) * (i + 1) as f64 / BLOCK as f64;
                        let dry = match o.side {
                            None => source.l[i] + source.r[i],
                            Some(0) => source.l[i],
                            Some(_) => source.r[i],
                        } * g;
                        to[i] = if late == engine.behind(&o.id) { dry } else { o.line.tick(dry, 0.0)[0] };
                    }
                    if n % LOOK == 0 && n >= o.late {
                        let at = ((n - o.late) * BLOCK) as u64;
                        let clean = |x: f64| (x * 1e5).round() / 1e5 + 0.0;
                        let event = Event { at, place: [x, spot.y, spot.z, spot.size].map(clean) };
                        if o.events.last().is_none_or(|e| e.place != event.place) {
                            o.events.push(if o.events.is_empty() { Event { at: 0, ..event } } else { event });
                        }
                    }
                }
                for i in 0..BLOCK {
                    if skip > 0 {
                        skip -= 1;
                        continue;
                    }
                    for (to, x) in frame.iter_mut().zip(&block) {
                        *to = x[i];
                    }
                    draft.push(&frame).map_err(wrong(path))?;
                }
            }
            let (peak, frames) = (draft.peak, draft.frames);
            let (xml, list) = describe(&objects, frames);
            let gain = draft.finish(path, None, &[(b"axml", xml.into_bytes()), (b"chna", list), (b"dbmd", extra(tracks))]).map_err(wrong(path))?;
            let lufs = lufs.join().map_err(|_| "the loudness could not be measured".to_string())??;
            Ok(told(tracks, lufs, peak, gain))
        })
    })
}

/// The names of the bed, with their labels and places.
const ROOM: [(&str, &str, [f64; 3]); 10] = [
    ("RoomCentricLeft", "RC_L", [-1.0, 1.0, 0.0]),
    ("RoomCentricRight", "RC_R", [1.0, 1.0, 0.0]),
    ("RoomCentricCenter", "RC_C", [0.0, 1.0, 0.0]),
    ("RoomCentricLFE", "RC_LFE", [-1.0, 1.0, -1.0]),
    ("RoomCentricLeftSideSurround", "RC_Lss", [-1.0, 0.0, 0.0]),
    ("RoomCentricRightSideSurround", "RC_Rss", [1.0, 0.0, 0.0]),
    ("RoomCentricLeftRearSurround", "RC_Lrs", [-1.0, -1.0, 0.0]),
    ("RoomCentricRightRearSurround", "RC_Rrs", [1.0, -1.0, 0.0]),
    ("RoomCentricLeftTopSurround", "RC_Lts", [-1.0, 0.0, 1.0]),
    ("RoomCentricRightTopSurround", "RC_Rts", [1.0, 0.0, 1.0]),
];

fn clock(samples: u64) -> String {
    let (seconds, rest) = (samples / RATE as u64, samples % RATE as u64);
    // rounded down, so that nothing ends after the sound does
    format!("{:02}:{:02}:{:02}.{:05}", seconds / 3600, seconds / 60 % 60, seconds % 60, rest * 100_000 / RATE as u64)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").chars().filter(|c| !c.is_control()).collect()
}

/// The text with what each track is, and the list of the tracks.
fn describe(objects: &[Object], frames: u64) -> (String, Vec<u8>) {
    let mut x = String::new();
    let end = clock(frames);
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ebuCoreMain xmlns=\"urn:ebu:metadata-schema:ebuCore_2016\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"urn:ebu:metadata-schema:ebuCore_2016 ebucore.xsd\" xml:lang=\"en\">\n<coreMetadata>\n<format>\n<audioFormatExtended>\n");
    let _ = write!(x, "<audioProgramme audioProgrammeID=\"APR_1001\" audioProgrammeName=\"Atmos_Master\" start=\"00:00:00.00000\" end=\"{end}\">\n<audioContentIDRef>ACO_1001</audioContentIDRef>\n</audioProgramme>\n");
    x.push_str("<audioContent audioContentID=\"ACO_1001\" audioContentName=\"Atmos_Master_Content\">\n");
    // those after the bed, as many as it has tracks, cannot be used
    let id = |n: usize| 0x1001 + n;
    let of = |k: usize| id(ROOM.len() + k);
    for n in std::iter::once(id(0)).chain((0..objects.len()).map(of)) {
        let _ = writeln!(x, "<audioObjectIDRef>AO_{n:04x}</audioObjectIDRef>");
    }
    x.push_str("<dialogue mixedContentKind=\"0\">2</dialogue>\n</audioContent>\n");
    let object = |x: &mut String, n: usize, name: &str, pack: String, tracks: std::ops::Range<usize>| {
        let _ = write!(x, "<audioObject audioObjectID=\"AO_{n:04x}\" audioObjectName=\"{name}\" start=\"00:00:00.00000\" duration=\"{end}\">\n<audioPackFormatIDRef>{pack}</audioPackFormatIDRef>\n");
        for t in tracks {
            let _ = writeln!(x, "<audioTrackUIDRef>ATU_{:08x}</audioTrackUIDRef>", t + 1);
        }
        x.push_str("</audioObject>\n");
    };
    let bed = ROOM.len();
    object(&mut x, id(0), "Atmos_Bed_1", "AP_00011001".into(), 0..bed);
    for (k, o) in objects.iter().enumerate() {
        object(&mut x, of(k), &escaped(&o.name), format!("AP_{:04x}{:04x}", 3, 0x1001 + k), bed + k..bed + k + 1);
    }
    x.push_str("<audioPackFormat audioPackFormatID=\"AP_00011001\" audioPackFormatName=\"AtmosCustomPackFormat1\" typeDefinition=\"DirectSpeakers\" typeLabel=\"0001\">\n");
    for n in 0..bed {
        let _ = writeln!(x, "<audioChannelFormatIDRef>AC_0001{:04x}</audioChannelFormatIDRef>", 0x1001 + n);
    }
    x.push_str("</audioPackFormat>\n");
    for k in 0..objects.len() {
        let n = 0x1001 + k;
        let _ = write!(x, "<audioPackFormat audioPackFormatID=\"AP_0003{n:04x}\" audioPackFormatName=\"Atmos_Obj_{0}\" typeDefinition=\"Objects\" typeLabel=\"0003\">\n<audioChannelFormatIDRef>AC_0003{n:04x}</audioChannelFormatIDRef>\n</audioPackFormat>\n", bed + k + 1);
    }
    for (n, (name, label, [a, b, c])) in ROOM.iter().enumerate() {
        let n = 0x1001 + n;
        let _ = write!(x, "<audioChannelFormat audioChannelFormatID=\"AC_0001{n:04x}\" audioChannelFormatName=\"{name}\" typeDefinition=\"DirectSpeakers\" typeLabel=\"0001\">\n<audioBlockFormat audioBlockFormatID=\"AB_0001{n:04x}_00000001\">\n<speakerLabel>{label}</speakerLabel>\n<cartesian>1</cartesian>\n<position coordinate=\"X\">{a:.5}</position>\n<position coordinate=\"Y\">{b:.5}</position>\n<position coordinate=\"Z\">{c:.5}</position>\n</audioBlockFormat>\n</audioChannelFormat>\n");
    }
    for (k, o) in objects.iter().enumerate() {
        let n = 0x1001 + k;
        let _ = writeln!(x, "<audioChannelFormat audioChannelFormatID=\"AC_0003{n:04x}\" audioChannelFormatName=\"Atmos_Obj_{}\" typeDefinition=\"Objects\" typeLabel=\"0003\">", bed + k + 1);
        let events: Vec<&Event> = o.events.iter().filter(|e| e.at < frames).collect();
        for (i, e) in events.iter().enumerate() {
            let until = events.get(i + 1).map_or(frames, |e| e.at);
            let [a, b, c, size] = e.place;
            // both are cut in the same way, so that each one ends where the next starts
            let long = |s: u64| s * 100_000 / RATE as u64;
            let long = long(until) - long(e.at);
            let long = format!("{:02}:{:02}:{:02}.{:05}", long / 360_000_000, long / 6_000_000 % 60, long / 100_000 % 60, long % 100_000);
            let _ = write!(x, "<audioBlockFormat audioBlockFormatID=\"AB_0003{n:04x}_{:08x}\" rtime=\"{}\" duration=\"{long}\">\n<cartesian>1</cartesian>\n<position coordinate=\"X\">{a:.5}</position>\n<position coordinate=\"Y\">{b:.5}</position>\n<position coordinate=\"Z\">{c:.5}</position>\n", i + 1, clock(e.at));
            if size > 0.0 {
                let _ = write!(x, "<width>{size:.5}</width>\n<depth>{size:.5}</depth>\n<height>{size:.5}</height>\n");
            }
            let _ = write!(x, "<jumpPosition interpolationLength=\"{}\">1</jumpPosition>\n</audioBlockFormat>\n", if i == 0 { "0" } else { "0.005208" });
        }
        x.push_str("</audioChannelFormat>\n");
    }
    let mut list = Vec::new();
    list.extend((bed as u16 + objects.len() as u16).to_le_bytes());
    list.extend((bed as u16 + objects.len() as u16).to_le_bytes());
    let mut uids = String::new();
    for t in 0..bed + objects.len() {
        let (kind, n, pack, name) = if t < bed { (1, 0x1001 + t, 0x1001, ROOM[t].0.to_string()) } else { (3, 0x1001 + t - bed, 0x1001 + t - bed, format!("Atmos_Obj_{}", t + 1)) };
        let (channel, stream, track) = (format!("AC_{kind:04x}{n:04x}"), format!("AS_{kind:04x}{n:04x}"), format!("AT_{kind:04x}{n:04x}_01"));
        let _ = write!(x, "<audioStreamFormat audioStreamFormatID=\"{stream}\" audioStreamFormatName=\"PCM_{name}\" formatDefinition=\"PCM\" formatLabel=\"0001\">\n<audioChannelFormatIDRef>{channel}</audioChannelFormatIDRef>\n<audioPackFormatIDRef>AP_{kind:04x}{pack:04x}</audioPackFormatIDRef>\n<audioTrackFormatIDRef>{track}</audioTrackFormatIDRef>\n</audioStreamFormat>\n");
        let _ = write!(uids, "<audioTrackFormat audioTrackFormatID=\"{track}\" audioTrackFormatName=\"PCM_{name}\" formatDefinition=\"PCM\" formatLabel=\"0001\">\n<audioStreamFormatIDRef>{stream}</audioStreamFormatIDRef>\n</audioTrackFormat>\n");
        list.extend((t as u16 + 1).to_le_bytes());
        list.extend(format!("ATU_{:08x}", t + 1).bytes());
        list.extend(track.bytes());
        list.extend(format!("AP_{kind:04x}{pack:04x}").bytes());
        list.push(0);
    }
    x.push_str(&uids);
    for t in 0..bed + objects.len() {
        let (kind, n, pack) = if t < bed { (1, 0x1001 + t, 0x1001) } else { (3, 0x1001 + t - bed, 0x1001 + t - bed) };
        let _ = write!(x, "<audioTrackUID UID=\"ATU_{:08x}\" sampleRate=\"{RATE}\" bitDepth=\"24\">\n<audioTrackFormatIDRef>AT_{kind:04x}{n:04x}_01</audioTrackFormatIDRef>\n<audioPackFormatIDRef>AP_{kind:04x}{pack:04x}</audioPackFormatIDRef>\n</audioTrackUID>\n", t + 1);
    }
    x.push_str("</audioFormatExtended>\n</format>\n</coreMetadata>\n</ebuCoreMain>\n");
    (x, list)
}

/// What the encoders of Dolby want to know, as in EBU Tech 3285 supplement 6.
fn extra(tracks: usize) -> Vec<u8> {
    let mut out = 0x0100_0006u32.to_le_bytes().to_vec();
    let mut part = |id: u8, data: Vec<u8>| {
        let size = data.len() as u16;
        let sum = data.iter().fold(size, |s, b| s.wrapping_add(*b as u16));
        out.push(id);
        out.extend(size.to_le_bytes());
        out.extend(data);
        out.push((!sum).wrapping_add(1) as u8);
    };
    let mut plus = vec![0u8; 96];
    (plus[1], plus[5], plus[8], plus[9]) = (0x47, 0x60, 0x24, 0x24);
    part(7, plus);
    let mut program = vec![0u8; 248];
    let tool = b"prodigee";
    program[..tool.len()].copy_from_slice(tool);
    program[32..32 + tool.len()].copy_from_slice(tool);
    (program[96], program[103], program[106], program[111]) = (1, 3, 1, 2);
    part(9, program);
    let mut each = 0xf872_6fbdu32.to_le_bytes().to_vec();
    each.extend((tracks as u16).to_le_bytes());
    each.push(0);
    for _ in 0..9 {
        // the renderer decides how much it turns down in fewer loudspeakers
        each.push(1);
        each.extend([0; 14]);
    }
    each.extend(vec![0; tracks]);
    // how far from the head: not said
    each.extend(vec![4; tracks]);
    part(10, each);
    out.push(0);
    out
}

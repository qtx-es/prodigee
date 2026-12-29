//! Takes the engine to the sound card. If there is none the song still runs,
//! in silence, so that the rest of the program can be used.

use prodigee_core::crew::Crew;
use prodigee_core::live::{self, Controller};
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// The devices that the person chose, by name; the ones of the system if there
/// are none.
#[derive(Clone, Default, PartialEq)]
pub struct Choice {
    pub output: Option<String>,
    pub input: Option<String>,
    /// First channel of the input that is heard: 0, 2, 4…
    pub first: usize,
    /// How many samples the card asks for each time; what the system says if
    /// there is none.
    pub buffer: Option<u32>,
}

/// The sizes that can be asked for.
pub const BUFFERS: [u32; 7] = [32, 64, 128, 256, 512, 1024, 2048];

/// This thread goes before the others of the computer, if the system lets it. If
/// not, everything works the same, with less certainty when there is much to do.
fn hurry(#[allow(unused_variables)] over: i32) {
    #[cfg(target_os = "linux")]
    // SAFETY: it only changes this thread, and what it reads is there.
    unsafe {
        let how = libc::sched_param { sched_priority: 60 + over };
        libc::pthread_setschedparam(libc::pthread_self(), libc::SCHED_FIFO | libc::SCHED_RESET_ON_FORK, &how);
    }
}

/// Those that help the one of the sound.
fn crew() -> Crew {
    Crew::of_this_computer(|| hurry(0))
}

/// The names of the outputs and of the inputs that there are.
pub fn devices() -> [Vec<String>; 2] {
    #[cfg(feature = "audio")]
    return card::devices();
    #[cfg(not(feature = "audio"))]
    Default::default()
}

pub struct Audio {
    pub choice: Choice,
    pub controller: Controller,
    /// Why it does not sound, if it does not.
    pub problem: Option<String>,
    /// The device is gone and it has to be opened again.
    pub lost: Arc<AtomicBool>,
    #[cfg(feature = "audio")]
    _stream: Option<cpal::Stream>,
    #[cfg(feature = "audio")]
    input: Option<cpal::Stream>,
    listening: bool,
    alive: Arc<AtomicBool>,
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.alive.store(false, Relaxed);
    }
}

impl Audio {
    /// Lets go of the devices: some of them are only for one at a time, and that
    /// can be the next one that is opened.
    pub fn end(&mut self) {
        self.alive.store(false, Relaxed);
        #[cfg(feature = "audio")]
        {
            self._stream = None;
            self.input = None;
        }
    }

    /// With another device.
    pub fn listen_again(&mut self) {
        self.listening = false;
    }

    /// Opens the microphone only while a track wants it. To be called on every
    /// frame: it tries once each time that it is wanted.
    pub fn listen(&mut self, wanted: bool) -> Result<(), String> {
        if wanted == self.listening {
            return Ok(());
        }
        self.listening = wanted;
        #[cfg(feature = "audio")]
        {
            self.input = None;
            if wanted {
                let input = card::listen(&mut self.controller, &self.choice, self.lost.clone()).map_err(|e| format!("Nothing to record from: {e}"))?;
                self.input = Some(input);
                return Ok(());
            }
        }
        self.controller.close_input();
        if wanted { Err("Nothing to record from: compiled without audio".into()) } else { Ok(()) }
    }
}

/// A microphone that is heard apart from the song, in one channel.
pub struct Booth {
    pub sound: rtrb::Consumer<f32>,
    pub sr: f64,
    pub lost: Arc<AtomicBool>,
    #[cfg(feature = "audio")]
    _stream: cpal::Stream,
}

impl Booth {
    pub fn open(choice: &Choice) -> Result<Booth, String> {
        #[cfg(feature = "audio")]
        return card::booth(choice);
        #[cfg(not(feature = "audio"))]
        {
            let _ = choice;
            Err("compiled without audio".into())
        }
    }
}

/// Nothing plays: for a song that has no window.
pub fn nothing() -> Audio {
    let (controller, _) = live::pair(&Project::default(), &Takes::new(), 48000.0);
    held(controller, None, Arc::default())
}

fn silent(project: &Project, takes: &Takes, problem: String) -> Audio {
    let (controller, mut player) = live::pair(project, takes, 48000.0);
    player.share(crew());
    let alive = Arc::new(AtomicBool::new(true));
    let running = alive.clone();
    std::thread::spawn(move || {
        let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
        let mut next = std::time::Instant::now();
        while running.load(Relaxed) {
            player.wake(live::now());
            player.render(&mut l.iter_mut().zip(&mut r));
            next += Duration::from_millis(10);
            std::thread::sleep(next.saturating_duration_since(std::time::Instant::now()));
        }
    });
    held(controller, Some(problem), alive)
}

fn held(controller: Controller, problem: Option<String>, alive: Arc<AtomicBool>) -> Audio {
    Audio {
        choice: Choice::default(),
        controller,
        problem,
        lost: Arc::default(),
        #[cfg(feature = "audio")]
        _stream: None,
        #[cfg(feature = "audio")]
        input: None,
        listening: false,
        alive,
    }
}

#[cfg(not(feature = "audio"))]
pub fn start(project: &Project, takes: &Takes, choice: &Choice) -> Audio {
    let _ = choice;
    silent(project, takes, "Compiled without audio".into())
}

#[cfg(feature = "audio")]
pub fn start(project: &Project, takes: &Takes, choice: &Choice) -> Audio {
    let mut audio = card::open(project, takes, choice).unwrap_or_else(|e| silent(project, takes, format!("No sound: {e}")));
    audio.choice = choice.clone();
    audio
}

#[cfg(test)]
mod tests {
    use prodigee_core::dsp::Resampler;

    #[test]
    fn the_microphone_keeps_its_pitch() {
        let mut resampler = Resampler::new(44100.0 / 48000.0);
        let mut out = Vec::new();
        for i in 0..44100 {
            let x = (std::f64::consts::TAU * 440.0 * i as f64 / 44100.0).sin();
            resampler.push([x, -x], |f| out.push(f));
        }
        assert!(out.len().abs_diff(48000) <= 2, "{}", out.len());
        // late by those that it needs to look at both sides
        let late = resampler.late() / 44100.0;
        for (i, [l, r]) in out.iter().enumerate().skip(200) {
            let x = (std::f64::consts::TAU * 440.0 * (i as f64 / 48000.0 - late)).sin();
            assert!((l - x).abs() < 0.001 && *r == -l, "{i}: {l} {x}");
        }
    }
}

#[cfg(feature = "audio")]
mod card {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use prodigee_core::dsp::Resampler;
    use prodigee_core::engine::Heard as Frame;
    use prodigee_core::live::{Player, Shared};
    use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};

    fn name(device: &cpal::Device) -> Option<String> {
        device.description().ok().map(|d| d.name().to_string())
    }

    pub fn devices() -> [Vec<String>; 2] {
        let host = cpal::default_host();
        let names = |all: &mut dyn Iterator<Item = cpal::Device>| {
            let mut names: Vec<_> = all.filter_map(|d| name(&d)).collect();
            names.sort();
            names.dedup();
            names
        };
        [
            host.output_devices().map(|mut d| names(&mut d)).unwrap_or_default(),
            host.input_devices().map(|mut d| names(&mut d)).unwrap_or_default(),
        ]
    }

    pub fn open(project: &Project, takes: &Takes, choice: &Choice) -> Result<Audio, String> {
        let host = cpal::default_host();
        // the one that was chosen can be unplugged
        let chosen = choice.output.as_ref().and_then(|n| host.output_devices().ok()?.find(|d| name(d).as_ref() == Some(n)));
        let device = chosen.or_else(|| host.default_output_device()).ok_or("there is no output device")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let format = config.sample_format();
        let start = |config: StreamConfig| {
            let (controller, mut player) = live::pair(project, takes, config.sample_rate as f32);
            player.share(crew());
            let lost = Arc::new(AtomicBool::new(false));
            let shared = controller.shared.clone();
            let stream = match format {
                SampleFormat::F32 => run::<f32>(&device, config, player, shared, lost.clone()),
                SampleFormat::F64 => run::<f64>(&device, config, player, shared, lost.clone()),
                SampleFormat::I16 => run::<i16>(&device, config, player, shared, lost.clone()),
                SampleFormat::U16 => run::<u16>(&device, config, player, shared, lost.clone()),
                SampleFormat::I24 => run::<cpal::I24>(&device, config, player, shared, lost.clone()),
                SampleFormat::I32 => run::<i32>(&device, config, player, shared, lost.clone()),
                other => return Err(format!("the device wants samples of type {other}")),
            };
            stream.map(|stream| (controller, stream, lost)).map_err(|e| e.to_string())
        };
        // a card can say that it takes a size, and then not take it
        let (controller, stream, lost) = match sized(&config, choice) {
            asked if asked.buffer_size != cpal::BufferSize::Default => start(asked).or_else(|_| start(config.into()))?,
            usual => start(usual)?,
        };
        Ok(Audio { choice: Choice::default(), controller, problem: None, lost, _stream: Some(stream), input: None, listening: false, alive: Arc::default() })
    }

    /// With the size that was asked for, or the nearest that it has.
    fn sized(config: &cpal::SupportedStreamConfig, choice: &Choice) -> StreamConfig {
        let mut asked: StreamConfig = config.clone().into();
        if let Some(n) = choice.buffer {
            asked.buffer_size = cpal::BufferSize::Fixed(match *config.buffer_size() {
                cpal::SupportedBufferSize::Range { min, max } if min <= max => n.clamp(min, max),
                _ => n,
            });
        }
        asked
    }

    fn run<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, mut player: Player, shared: Arc<Shared>, lost: Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error> {
        const PART: usize = 2048;
        let channels = config.channels as usize;
        let mut sound = [0f32; PART];
        let mut first = true;
        let stream = device.build_output_stream(
            config,
            move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
                if std::mem::take(&mut first) {
                    hurry(5);
                }
                let time = info.timestamp();
                shared.output_delay.store(time.playback.duration_since(time.callback).as_secs_f32().to_bits(), Relaxed);
                player.wake(live::now());
                for part in data.chunks_mut(PART / channels * channels) {
                    let sound = &mut sound[..part.len()];
                    player.render_all(sound, channels);
                    part.iter_mut().zip(sound).for_each(|(to, x)| *to = T::from_sample(*x));
                }
            },
            on_error(lost),
            None,
        )?;
        stream.play()?;
        Ok(stream)
    }

    fn on_error(lost: Arc<AtomicBool>) -> impl FnMut(cpal::Error) + Send + 'static {
        move |error| {
            eprintln!("audio: {error}");
            if !matches!(error.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                lost.store(true, Relaxed);
            }
        }
    }

    fn microphone(choice: &Choice) -> Result<cpal::Device, String> {
        let host = cpal::default_host();
        let chosen = choice.input.as_ref().and_then(|n| host.input_devices().ok()?.find(|d| name(d).as_ref() == Some(n)));
        chosen.or_else(|| host.default_input_device()).ok_or_else(|| "there is no input device".into())
    }

    pub fn booth(choice: &Choice) -> Result<Booth, String> {
        let device = microphone(choice)?;
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let format = config.sample_format();
        let config: StreamConfig = config.into();
        let sr = config.sample_rate as f64;
        // whoever reads it can be late by some seconds
        let (sink, sound) = rtrb::RingBuffer::new(config.sample_rate as usize * 8);
        let lost = Arc::new(AtomicBool::new(false));
        let stream = match format {
            SampleFormat::F32 => sit::<f32>(&device, config, choice.first, sink, lost.clone()),
            SampleFormat::F64 => sit::<f64>(&device, config, choice.first, sink, lost.clone()),
            SampleFormat::I16 => sit::<i16>(&device, config, choice.first, sink, lost.clone()),
            SampleFormat::U16 => sit::<u16>(&device, config, choice.first, sink, lost.clone()),
            SampleFormat::I24 => sit::<cpal::I24>(&device, config, choice.first, sink, lost.clone()),
            SampleFormat::I32 => sit::<i32>(&device, config, choice.first, sink, lost.clone()),
            other => return Err(format!("the input gives samples of type {other}")),
        }
        .map_err(|e| e.to_string())?;
        Ok(Booth { sound, sr, lost, _stream: stream })
    }

    fn sit<T: SizedSample>(device: &cpal::Device, config: StreamConfig, first: usize, mut sink: rtrb::Producer<f32>, lost: Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error>
    where
        f32: FromSample<T>,
    {
        let channels = config.channels as usize;
        let first = if first < channels { first } else { 0 };
        let stream = device.build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                for frame in data.chunks_exact(channels) {
                    let _ = sink.push(f32::from_sample(frame[first]));
                }
            },
            on_error(lost),
            None,
        )?;
        stream.play()?;
        Ok(stream)
    }

    /// The microphone, at the rate of the engine.
    pub fn listen(controller: &mut Controller, choice: &Choice, lost: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
        let device = microphone(choice)?;
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let same = device.supported_input_configs().ok().and_then(|mut all| {
            all.find_map(|c| (c.channels() == config.channels() && c.sample_format() == config.sample_format()).then(|| c.try_with_sample_rate(controller.sr as u32)).flatten())
        });
        let usual = same.unwrap_or(config);
        let asked = sized(&usual, choice);
        if asked.buffer_size != cpal::BufferSize::Default
            && let Ok(stream) = listen_with(&device, asked, usual.sample_format(), controller, choice, lost.clone())
        {
            return Ok(stream);
        }
        listen_with(&device, usual.into(), usual.sample_format(), controller, choice, lost)
    }

    fn listen_with(device: &cpal::Device, config: StreamConfig, format: SampleFormat, controller: &mut Controller, choice: &Choice, lost: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
        let sink = controller.open_input().ok_or("the engine does not answer")?;
        let shared = controller.shared.clone();
        let ratio = config.sample_rate as f64 / controller.sr as f64;
        match format {
            SampleFormat::F32 => hear::<f32>(device, config, choice.first, sink, ratio, shared, lost),
            SampleFormat::F64 => hear::<f64>(device, config, choice.first, sink, ratio, shared, lost),
            SampleFormat::I16 => hear::<i16>(device, config, choice.first, sink, ratio, shared, lost),
            SampleFormat::U16 => hear::<u16>(device, config, choice.first, sink, ratio, shared, lost),
            SampleFormat::I24 => hear::<cpal::I24>(device, config, choice.first, sink, ratio, shared, lost),
            SampleFormat::I32 => hear::<i32>(device, config, choice.first, sink, ratio, shared, lost),
            other => return Err(format!("the input gives samples of type {other}")),
        }
        .map_err(|e| e.to_string())
    }

    fn hear<T: SizedSample>(device: &cpal::Device, config: StreamConfig, first: usize, mut sink: rtrb::Producer<Frame>, ratio: f64, shared: Arc<Shared>, lost: Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error>
    where
        f32: FromSample<T>,
    {
        let channels = config.channels as usize;
        let first = if first < channels { first } else { 0 };
        let mut resampler = Resampler::new(ratio);
        let late = resampler.late() as f32 / config.sample_rate as f32;
        let stream = device.build_input_stream(
            config,
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                let time = info.timestamp();
                shared.input_delay.store((time.callback.duration_since(time.capture).as_secs_f32() + late).to_bits(), Relaxed);
                for frame in data.chunks_exact(channels) {
                    let l = f32::from_sample(frame[first]);
                    let r = frame.get(first + 1).map_or(l, |r| f32::from_sample(*r));
                    // if the engine does not read, what is lost is the newest
                    resampler.push([l as f64, r as f64], |frame| {
                        let _ = sink.push(frame.map(|x| x as f32));
                    });
                }
            },
            on_error(lost),
            None,
        )?;
        stream.play()?;
        Ok(stream)
    }
}

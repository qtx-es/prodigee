//! Takes the engine to the sound card. If there is none the song still runs,
//! in silence, so that the rest of the program can be used.

use prodigee_core::live::{self, Controller};
use prodigee_core::project::Project;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

pub struct Audio {
    pub controller: Controller,
    /// Why it does not sound, if it does not.
    pub problem: Option<String>,
    /// The device is gone and it has to be opened again.
    pub lost: Arc<AtomicBool>,
    #[cfg(feature = "audio")]
    _stream: Option<cpal::Stream>,
    alive: Arc<AtomicBool>,
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.alive.store(false, Relaxed);
    }
}

fn silent(project: &Project, problem: String) -> Audio {
    let (controller, mut player) = live::pair(project, 48000.0);
    let alive = Arc::new(AtomicBool::new(true));
    let running = alive.clone();
    std::thread::spawn(move || {
        let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
        let mut next = std::time::Instant::now();
        while running.load(Relaxed) {
            player.render(&mut l.iter_mut().zip(&mut r));
            next += Duration::from_millis(10);
            std::thread::sleep(next.saturating_duration_since(std::time::Instant::now()));
        }
    });
    Audio {
        controller,
        problem: Some(problem),
        lost: Arc::default(),
        #[cfg(feature = "audio")]
        _stream: None,
        alive,
    }
}

#[cfg(not(feature = "audio"))]
pub fn start(project: &Project) -> Audio {
    silent(project, "Compiled without audio".into())
}

#[cfg(feature = "audio")]
pub fn start(project: &Project) -> Audio {
    card::open(project).unwrap_or_else(|e| silent(project, format!("No sound: {e}")))
}

#[cfg(feature = "audio")]
mod card {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use prodigee_core::live::Player;
    use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};

    pub fn open(project: &Project) -> Result<Audio, String> {
        let device = cpal::default_host().default_output_device().ok_or("there is no output device")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let format = config.sample_format();
        let config: StreamConfig = config.into();
        let (controller, player) = live::pair(project, config.sample_rate as f32);
        let lost = Arc::new(AtomicBool::new(false));
        let stream = match format {
            SampleFormat::F32 => run::<f32>(&device, config, player, lost.clone()),
            SampleFormat::F64 => run::<f64>(&device, config, player, lost.clone()),
            SampleFormat::I16 => run::<i16>(&device, config, player, lost.clone()),
            SampleFormat::U16 => run::<u16>(&device, config, player, lost.clone()),
            SampleFormat::I24 => run::<cpal::I24>(&device, config, player, lost.clone()),
            SampleFormat::I32 => run::<i32>(&device, config, player, lost.clone()),
            other => return Err(format!("the device wants samples of type {other}")),
        }
        .map_err(|e| e.to_string())?;
        Ok(Audio { controller, problem: None, lost, _stream: Some(stream), alive: Arc::default() })
    }

    fn run<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, mut player: Player, lost: Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error> {
        const PART: usize = 256;
        let channels = config.channels as usize;
        let stream = device.build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let (mut l, mut r) = ([0.0; PART], [0.0; PART]);
                for part in data.chunks_mut(PART * channels) {
                    let n = part.len() / channels;
                    player.render(&mut l[..n].iter_mut().zip(&mut r[..n]));
                    for (i, frame) in part.chunks_mut(channels).enumerate() {
                        match frame {
                            [one] => *one = T::from_sample((l[i] + r[i]) * 0.5),
                            [left, right, others @ ..] => {
                                *left = T::from_sample(l[i]);
                                *right = T::from_sample(r[i]);
                                others.fill(T::from_sample(0.0));
                            }
                            [] => {}
                        }
                    }
                }
            },
            move |error: cpal::Error| match error.kind() {
                ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => eprintln!("audio: {error}"),
                _ => {
                    eprintln!("audio: {error}");
                    lost.store(true, Relaxed);
                }
            },
            None,
        )?;
        stream.play()?;
        Ok(stream)
    }
}

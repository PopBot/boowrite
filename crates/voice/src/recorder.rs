//! Microphone capture. The stream is opened early but stays paused, so recording starts fast and
//! the system's "microphone in use" light only shows while you dictate.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    mpsc::Sender,
};

use anyhow::{Context, Result, anyhow};
use cpal::{
    Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use serde::Serialize;

use crate::scribe::Command;

/// Software devices that carry other apps' sound, not your voice.
const VIRTUAL: &[&str] = &[
    "blackhole",
    "parallels",
    "soundflower",
    "loopback",
    "zoomaudio",
    "microsoft teams",
    "vb-cable",
    "cable output",
    "voicemeeter",
    "stereo mix",
    "monitor of",
    "aggregate",
];

#[derive(Default)]
struct Shared {
    /// Where audio goes. Empty while not recording.
    sink: Mutex<Option<Sender<Command>>>,
    /// Loudness of the latest audio, 0.0 to 1.0, stored as bits.
    level: AtomicU32,
    /// The device went away or changed. Reopen before the next recording.
    stale: AtomicBool,
}

struct Open {
    stream: Stream,
    device: String,
    rate: u32,
}

#[derive(Default)]
pub struct Recorder {
    shared: Arc<Shared>,
    open: Option<Open>,
    preferred: Option<String>,
}

/// Reads the live loudness from another thread.
#[derive(Clone)]
pub struct Meter(Arc<Shared>);

impl Meter {
    pub fn level(&self) -> f32 {
        f32::from_bits(self.0.level.load(Relaxed))
    }
}

impl Recorder {
    /// `preferred` picks a microphone by name. `None` chooses automatically.
    pub fn new(preferred: Option<String>) -> Self {
        Self { preferred, ..Self::default() }
    }

    pub fn meter(&self) -> Meter {
        Meter(self.shared.clone())
    }

    /// Open the right microphone without starting it. Cheap when nothing changed.
    pub fn prepare(&mut self) -> Result<&str> {
        let (device, name) = self.pick()?;
        let stale = self.shared.stale.swap(false, Relaxed);
        let reusable = !stale && self.open.as_ref().is_some_and(|open| open.device == name);
        if !reusable {
            self.open = None;
            self.open = Some(self.connect(&device, name)?);
        }
        Ok(&self.open.as_ref().expect("just opened").device)
    }

    /// Start sending audio. `Command::Begin` is sent first.
    pub fn start(&mut self, sink: Sender<Command>) -> Result<()> {
        self.prepare()?;
        let begin = |open: &Open| sink.send(Command::Begin { rate: open.rate });
        begin(self.open.as_ref().expect("prepared")).context("the speech engine is not running")?;
        *self.shared.sink.lock().unwrap() = Some(sink.clone());
        if self.open.as_ref().expect("prepared").stream.play().is_ok() {
            return Ok(());
        }
        // The device may have changed while we were idle. Reopen it once.
        self.shared.stale.store(true, Relaxed);
        let retry = self.prepare().map(|_| ()).and_then(|()| {
            let open = self.open.as_ref().expect("prepared");
            begin(open)?;
            open.stream.play().context("the microphone would not start")
        });
        if retry.is_err() {
            self.stop();
            let _ = sink.send(Command::Cancel);
        }
        retry
    }

    /// True when the microphone went away during a recording.
    pub fn failed(&self) -> bool {
        self.shared.stale.load(Relaxed)
    }

    pub fn stop(&mut self) {
        *self.shared.sink.lock().unwrap() = None;
        self.shared.level.store(0, Relaxed);
        if let Some(open) = &self.open
            && open.stream.pause().is_err()
        {
            self.open = None;
        }
    }

    /// Choose a microphone by name. `None` chooses automatically.
    pub fn prefer(&mut self, name: Option<String>) {
        self.preferred = name;
    }

    fn pick(&self) -> Result<(Device, String)> {
        let host = cpal::default_host();
        if let Some(wanted) = &self.preferred {
            let named = host.input_devices()?.map(with_name).find(|(_, name)| name == wanted);
            if let Some(found) = named {
                return Ok(found);
            }
            // It is unplugged. Using another one beats losing your words.
        }
        match host.default_input_device().map(with_name) {
            Some(found) if !is_virtual(&found.1) => Ok(found),
            fallback => host
                .input_devices()?
                .map(with_name)
                .find(|(_, name)| !is_virtual(name))
                .or(fallback)
                .context("no microphone is connected"),
        }
    }

    fn connect(&self, device: &Device, name: String) -> Result<Open> {
        let config =
            device.default_input_config().context("the microphone has no usable format")?;
        let stream = match config.sample_format() {
            SampleFormat::F32 => self.build::<f32>(device, config.config()),
            SampleFormat::I16 => self.build::<i16>(device, config.config()),
            SampleFormat::I32 => self.build::<i32>(device, config.config()),
            SampleFormat::U16 => self.build::<u16>(device, config.config()),
            other => Err(anyhow!("the microphone uses an unsupported format: {other}")),
        }?;
        Ok(Open { stream, device: name, rate: config.sample_rate() })
    }

    fn build<T>(&self, device: &Device, config: cpal::StreamConfig) -> Result<Stream>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        let channels = usize::from(config.channels.max(1));
        let (data, errors) = (self.shared.clone(), self.shared.clone());
        let stream = device.build_input_stream::<T, _, _>(
            config,
            move |samples, _| {
                let sink = data.sink.lock().unwrap();
                let Some(sink) = sink.as_ref() else { return };
                let mono = to_mono(samples, channels);
                data.level.store(loudness(&mono).to_bits(), Relaxed);
                let _ = sink.send(Command::Audio(mono));
            },
            move |error| {
                if !matches!(error.kind(), ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged) {
                    errors.stale.store(true, Relaxed);
                }
                eprintln!("microphone: {error}");
            },
            None,
        )?;
        Ok(stream)
    }
}

fn with_name(device: Device) -> (Device, String) {
    let name = device.description().map(|d| d.name().to_owned()).unwrap_or_default();
    (device, name)
}

#[derive(Clone, Debug, Serialize)]
pub struct Microphone {
    pub name: String,
    /// Made by software, such as BlackHole. It carries other sounds, not your voice.
    pub software: bool,
}

/// Every microphone: the one used automatically, and all that are connected, real ones first.
pub fn microphones() -> Result<(Option<String>, Vec<Microphone>)> {
    let automatic = Recorder::default().pick().ok().map(|(_, name)| name);
    let mut all: Vec<_> = cpal::default_host()
        .input_devices()?
        .map(|device| with_name(device).1)
        .map(|name| Microphone { software: is_virtual(&name), name })
        .collect();
    all.sort_by_key(|microphone| microphone.software);
    all.dedup_by(|a, b| a.name == b.name);
    Ok((automatic, all))
}

fn is_virtual(name: &str) -> bool {
    let name = name.to_lowercase();
    VIRTUAL.iter().any(|known| name.contains(known))
}

/// Average the channels that carry sound. A silent second channel must not halve the volume.
fn to_mono<T: SizedSample>(samples: &[T], channels: usize) -> Vec<f32>
where
    f32: FromSample<T>,
{
    samples
        .chunks_exact(channels)
        .map(|frame| {
            let (sum, live) = frame
                .iter()
                .map(|s| f32::from_sample_(*s))
                .fold((0.0, 0u32), |(sum, live), s| (sum + s, live + u32::from(s != 0.0)));
            sum / live.max(1) as f32
        })
        .collect()
}

/// Map loudness to 0.0..=1.0 on a scale where a whisper still moves the bars.
fn loudness(samples: &[f32]) -> f32 {
    let power = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
    let decibels = 10.0 * power.max(1e-10).log10();
    ((decibels + 65.0) / 50.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_to_mono_and_ignores_silent_channels() {
        assert_eq!(to_mono(&[0.5f32, 0.5, 0.2, 0.4], 2), [0.5, 0.3]);
        assert_eq!(to_mono(&[0.5f32, 0.0, 0.0, 0.0], 2), [0.5, 0.0]);
    }

    #[test]
    fn whisper_is_visible_and_silence_is_flat() {
        assert_eq!(loudness(&[0.0; 100]), 0.0);
        assert!(loudness(&[0.005; 100]) > 0.3);
        assert_eq!(loudness(&[1.0; 100]), 1.0);
    }

    #[test]
    fn skips_software_devices() {
        assert!(is_virtual("BlackHole 2ch") && is_virtual("Parallels Access Sound"));
        assert!(!is_virtual("MacBook Pro Microphone") && !is_virtual("Zone 900 Receiver"));
    }
}

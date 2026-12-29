//! Microphone capture on a dedicated thread (cpal streams are not `Send` on every platform, so the stream
//! lives and dies on this thread; the rest of the app talks to it through channels).
//!
//! Audio is turned into 16 kHz mono *as it arrives*, so a recording costs 64 KB per second whatever the
//! microphone delivers (a 48 kHz stereo device would otherwise need 384 KB per second, six times as much).

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use kaapi_core::audio;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Never keep more than this much audio (a forgotten recording must not eat all memory): 5 min = 19 MB.
const MAX_SECONDS: usize = 300;
const MAX_SAMPLES: usize = MAX_SECONDS * audio::TARGET_RATE as usize;

type LevelFn = Arc<dyn Fn(f32) + Send + Sync>;

/// Which microphone to record with.
#[derive(Debug, Clone, Default)]
pub struct MicChoice {
    /// Device name; empty = the system default.
    pub name: String,
    /// If the default is a Bluetooth headset, use the computer's own microphone instead (as in Hex).
    pub prefer_builtin: bool,
}

/// Names of the input devices, for the settings window.
pub fn microphones() -> Vec<String> {
    cpal::default_host().input_devices().map(|ds| ds.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

fn is_bluetooth(name: &str) -> bool {
    let n = name.to_lowercase();
    ["airpods", "bluetooth", "headset", "buds", "beats", "wh-1000", "bose", "jabra", "hands-free", "handsfree"].iter().any(|k| n.contains(k))
}

fn is_builtin(name: &str) -> bool {
    let n = name.to_lowercase();
    ["macbook", "built-in", "internal", "imac", "microphone array", "realtek"].iter().any(|k| n.contains(k))
}

/// The device to record from, following `choice`. Falls back to the system default.
pub fn pick_input(host: &cpal::Host, choice: &MicChoice) -> Option<cpal::Device> {
    let named = |want: &str| host.input_devices().ok()?.find(|d| d.name().map(|n| n == want).unwrap_or(false));
    if !choice.name.is_empty() {
        if let Some(d) = named(&choice.name) {
            return Some(d);
        }
        log::warn!("microphone \"{}\" not found, using the default", choice.name);
    }
    let default = host.default_input_device()?;
    if choice.prefer_builtin && default.name().map(|n| is_bluetooth(&n)).unwrap_or(false) {
        if let Some(builtin) = host.input_devices().ok()?.find(|d| d.name().map(|n| is_builtin(&n) && !is_bluetooth(&n)).unwrap_or(false)) {
            log::info!("default microphone is Bluetooth; recording with {} instead", builtin.name().unwrap_or_default());
            return Some(builtin);
        }
    }
    Some(default)
}

enum Cmd {
    Start { level: LevelFn, mic: MicChoice, reply: Sender<Result<(), String>> },
    Stop { reply: Sender<Option<Vec<f32>>> },
}

struct Active {
    stream: cpal::Stream,
    buf: Arc<Mutex<Vec<f32>>>, // already 16 kHz mono
}

pub struct Recorder {
    tx: Sender<Cmd>,
}

impl Recorder {
    pub fn new() -> Recorder {
        let (tx, rx) = mpsc::channel::<Cmd>();
        std::thread::Builder::new()
            .name("kaapi-recorder".into())
            .spawn(move || {
                let mut active: Option<Active> = None;
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        Cmd::Start { level, mic, reply } => {
                            active = None; // drop any previous stream first
                            match open(level, &mic) {
                                Ok(a) => {
                                    active = Some(a);
                                    let _ = reply.send(Ok(()));
                                }
                                Err(e) => {
                                    let _ = reply.send(Err(e));
                                }
                            }
                        }
                        Cmd::Stop { reply } => {
                            let out = active.take().map(|a| {
                                drop(a.stream); // stops capture
                                // hand the samples over without copying them
                                a.buf.lock().map(|mut b| std::mem::take(&mut *b)).unwrap_or_default()
                            });
                            let _ = reply.send(out);
                        }
                    }
                }
            })
            .expect("spawn recorder thread");
        Recorder { tx }
    }

    /// Start capturing from the default microphone. `on_level` gets a 0..1 loudness ~20×/s.
    pub fn start(&self, mic: MicChoice, on_level: impl Fn(f32) + Send + Sync + 'static) -> Result<(), String> {
        let (reply, rx) = mpsc::channel();
        self.tx.send(Cmd::Start { level: Arc::new(on_level), mic, reply }).map_err(|_| "recorder thread is gone".to_string())?;
        rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "microphone did not start in time".to_string())?
    }

    /// Stop and return the recording as mono 16 kHz samples (None if nothing was recording).
    pub fn stop(&self) -> Option<Vec<f32>> {
        let (reply, rx) = mpsc::channel();
        self.tx.send(Cmd::Stop { reply }).ok()?;
        rx.recv_timeout(Duration::from_secs(10)).ok().flatten()
    }
}

fn open(level: LevelFn, mic: &MicChoice) -> Result<Active, String> {
    let host = cpal::default_host();
    let device = pick_input(&host, mic).ok_or_else(|| "No microphone found".to_string())?;
    let supported = device.default_input_config().map_err(|e| format!("Cannot read microphone settings: {e}"))?;
    let rate = supported.sample_rate().0;
    let channels = supported.channels();
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    // room for 10 s up front so short clips never reallocate inside the audio callback
    let buf = Arc::new(Mutex::new(Vec::<f32>::with_capacity(audio::TARGET_RATE as usize * 10)));

    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, &config, buf.clone(), level, rate, channels),
        SampleFormat::I16 => build::<i16>(&device, &config, buf.clone(), level, rate, channels),
        SampleFormat::U16 => build::<u16>(&device, &config, buf.clone(), level, rate, channels),
        SampleFormat::I32 => build::<i32>(&device, &config, buf.clone(), level, rate, channels),
        SampleFormat::F64 => build::<f64>(&device, &config, buf.clone(), level, rate, channels),
        other => return Err(format!("Unsupported microphone sample format: {other:?}")),
    }
    .map_err(|e| format!("Cannot open the microphone: {e}"))?;
    stream.play().map_err(|e| format!("Cannot start the microphone: {e}"))?;
    Ok(Active { stream, buf })
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    buf: Arc<Mutex<Vec<f32>>>,
    level: LevelFn,
    rate: u32,
    channels: u16,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut conv = audio::MonoConverter::new(rate, channels);
    let mut block: Vec<f32> = Vec::with_capacity(4096); // reused: no allocation per callback
    let mut last_level = Instant::now();
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            block.clear();
            conv.push(data, |s| f32::from_sample(s), &mut block);
            if let Ok(mut b) = buf.lock() {
                if b.len() + block.len() <= MAX_SAMPLES {
                    b.extend_from_slice(&block);
                }
            }
            if last_level.elapsed() >= Duration::from_millis(50) {
                last_level = Instant::now();
                level(audio::level(&block));
            }
        },
        |e| log::error!("audio stream error: {e}"),
        None,
    )
}

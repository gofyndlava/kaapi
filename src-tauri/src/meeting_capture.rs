//! Capture for meetings: two live 16 kHz mono streams.
//!
//! * **You**  — the default microphone (cpal, every platform)
//! * **Them** — what the computer is playing, i.e. the other people on the call:
//!     * macOS:   ScreenCaptureKit audio (needs Screen Recording permission, macOS 13+)
//!     * Windows: WASAPI loopback of the default output device (cpal, no permission)
//!     * Linux:   the PipeWire / PulseAudio monitor of the default output, via `parec`
//!
//! Audio arrives on capture threads and is handed to `on_audio` in blocks of roughly 100 ms. If the call
//! audio can't be captured, the meeting still runs with the microphone alone and `Capture::them_error`
//! says why.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use kaapi_core::audio::MonoConverter;
use kaapi_core::meeting::Track;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

pub type AudioFn = Arc<dyn Fn(Track, Vec<f32>) + Send + Sync>;

pub struct Capture {
    stop: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
    pub them_error: Option<String>,
    #[cfg(target_os = "macos")]
    sck: Option<screencapturekit::prelude::SCStream>,
    #[cfg(target_os = "linux")]
    parec: Option<std::process::Child>,
}

impl Capture {
    /// Start both tracks. Fails only if the microphone can't be opened.
    pub fn start(mic: crate::recorder::MicChoice, on_audio: AudioFn) -> Result<Capture, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let mut threads = Vec::new();

        // ---- You: microphone ----------------------------------------------------------------------
        threads.push(cpal_thread(Track::You, false, mic, stop.clone(), on_audio.clone())?);

        let mut cap = Capture {
            stop: stop.clone(),
            threads,
            them_error: None,
            #[cfg(target_os = "macos")]
            sck: None,
            #[cfg(target_os = "linux")]
            parec: None,
        };

        // ---- Them: system audio -------------------------------------------------------------------
        #[cfg(target_os = "windows")]
        match cpal_thread(Track::Them, true, Default::default(), stop.clone(), on_audio.clone()) {
            Ok(t) => cap.threads.push(t),
            Err(e) => cap.them_error = Some(e),
        }
        #[cfg(target_os = "macos")]
        match mac::start(on_audio.clone()) {
            Ok(s) => cap.sck = Some(s),
            Err(e) => cap.them_error = Some(e),
        }
        #[cfg(target_os = "linux")]
        match linux::start(stop.clone(), on_audio.clone()) {
            Ok((child, t)) => {
                cap.parec = Some(child);
                cap.threads.push(t);
            }
            Err(e) => cap.them_error = Some(e),
        }

        if let Some(e) = &cap.them_error {
            log::warn!("meeting: call audio unavailable, recording microphone only: {e}");
        }
        Ok(cap)
    }

    /// Stop everything and wait for the capture threads to finish their last block.
    pub fn stop(mut self) {
        self.stop.store(true, SeqCst);
        #[cfg(target_os = "macos")]
        if let Some(s) = self.sck.take() {
            let _ = s.stop_capture();
        }
        #[cfg(target_os = "linux")]
        if let Some(mut c) = self.parec.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

/// Mono 16 kHz in ~100 ms blocks from interleaved device audio. Converts in place: the only allocation is the
/// one 100 ms block handed on, ten times a second.
struct Chunker {
    conv: MonoConverter,
    out: Vec<f32>,
}

impl Chunker {
    const BLOCK: usize = 1600; // 100 ms at 16 kHz

    fn new(rate: u32, channels: u16) -> Self {
        Chunker { conv: MonoConverter::new(rate, channels), out: Vec::with_capacity(Self::BLOCK * 2) }
    }
    fn push<T: Copy>(&mut self, interleaved: &[T], f: impl Fn(T) -> f32) -> Option<Vec<f32>> {
        self.conv.push(interleaved, f, &mut self.out);
        (self.out.len() >= Self::BLOCK).then(|| std::mem::replace(&mut self.out, Vec::with_capacity(Self::BLOCK * 2)))
    }
}

/// Opens a cpal stream on its own thread (streams aren't `Send` everywhere) and keeps it alive until `stop`.
/// `loopback` captures the default *output* device (WASAPI loopback on Windows).
fn cpal_thread(track: Track, loopback: bool, mic: crate::recorder::MicChoice, stop: Arc<AtomicBool>, on_audio: AudioFn) -> Result<std::thread::JoinHandle<()>, String> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let handle = std::thread::Builder::new()
        .name(format!("kaapi-meeting-{}", track.label().to_lowercase()))
        .spawn(move || {
            let stream = match open_cpal(track, loopback, &mic, on_audio) {
                Ok(s) => s,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            let _ = ready_tx.send(Ok(()));
            while !stop.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(50));
            }
            drop(stream);
        })
        .map_err(|e| e.to_string())?;
    ready_rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "audio device did not start in time".to_string())??;
    Ok(handle)
}

fn open_cpal(track: Track, loopback: bool, mic: &crate::recorder::MicChoice, on_audio: AudioFn) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let (device, supported) = if loopback {
        let d = host.default_output_device().ok_or("No speakers or headphones found")?;
        let c = d.default_output_config().map_err(|e| format!("Cannot read output settings: {e}"))?;
        (d, c)
    } else {
        let d = crate::recorder::pick_input(&host, mic).ok_or("No microphone found")?;
        let c = d.default_input_config().map_err(|e| format!("Cannot read microphone settings: {e}"))?;
        (d, c)
    };
    let (rate, channels, format) = (supported.sample_rate().0, supported.channels(), supported.sample_format());
    let config: cpal::StreamConfig = supported.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, &config, track, rate, channels, on_audio),
        SampleFormat::I16 => build::<i16>(&device, &config, track, rate, channels, on_audio),
        SampleFormat::U16 => build::<u16>(&device, &config, track, rate, channels, on_audio),
        SampleFormat::I32 => build::<i32>(&device, &config, track, rate, channels, on_audio),
        SampleFormat::F64 => build::<f64>(&device, &config, track, rate, channels, on_audio),
        other => return Err(format!("Unsupported audio format: {other:?}")),
    }
    .map_err(|e| format!("Cannot open audio for {}: {e}", track.label()))?;
    stream.play().map_err(|e| format!("Cannot start audio for {}: {e}", track.label()))?;
    Ok(stream)
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    track: Track,
    rate: u32,
    channels: u16,
    on_audio: AudioFn,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut chunker = Chunker::new(rate, channels);
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            if let Some(chunk) = chunker.push(data, |s| f32::from_sample(s)) {
                on_audio(track, chunk);
            }
        },
        move |e| log::error!("meeting audio ({}) error: {e}", track.label()),
        None,
    )
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{AudioFn, Chunker};
    use kaapi_core::meeting::Track;
    use screencapturekit::prelude::*;
    use std::sync::Mutex;

    struct Handler {
        on_audio: AudioFn,
        chunker: Mutex<Chunker>,
    }

    impl SCStreamOutputTrait for Handler {
        fn did_output_sample_buffer(&self, sample: CMSampleBuffer, of_type: SCStreamOutputType) {
            if !matches!(of_type, SCStreamOutputType::Audio) {
                return;
            }
            let Ok(list) = sample.audio_buffer_list() else { return };
            // ScreenCaptureKit delivers 32-bit float, one buffer per channel (we ask for one channel).
            let mut mono: Vec<f32> = Vec::new();
            let mut buffers = 0usize;
            for buffer in &list {
                let samples: Vec<f32> = buffer.data().chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                if mono.is_empty() {
                    mono = samples;
                } else {
                    for (m, s) in mono.iter_mut().zip(samples) {
                        *m += s;
                    }
                }
                buffers += 1;
            }
            if buffers > 1 {
                mono.iter_mut().for_each(|m| *m /= buffers as f32);
            }
            if mono.is_empty() {
                return;
            }
            if let Ok(mut c) = self.chunker.lock() {
                if let Some(chunk) = c.push(&mono, |s| s) {
                    (self.on_audio)(Track::Them, chunk);
                }
            }
        }
    }

    /// Capture everything the Mac plays (minus Kaapi itself). Needs Screen Recording permission.
    pub fn start(on_audio: AudioFn) -> Result<SCStream, String> {
        let content = SCShareableContent::get().map_err(|e| format!("Screen Recording permission is needed to hear the call ({e})"))?;
        let display = content.displays().into_iter().next().ok_or("No display found")?;
        let filter = SCContentFilter::create()
            .with_display(&display)
            .with_excluding_windows(&[])
            .build()
            .map_err(|e| format!("Cannot set up call audio capture: {e}"))?;
        let config = SCStreamConfiguration::new()
            .with_width(2)
            .with_height(2)
            .with_minimum_frame_interval(&CMTime::new(1, 1))
            .with_captures_audio(true)
            .with_excludes_current_process_audio(true)
            .with_sample_rate(16_000)
            .with_channel_count(1);
        let mut stream = SCStream::new(&filter, &config).map_err(|e| format!("Cannot start call audio capture: {e}"))?;
        stream
            .add_output_handler(Handler { on_audio, chunker: Mutex::new(Chunker::new(16_000, 1)) }, SCStreamOutputType::Audio)
            .map_err(|e| format!("Cannot receive call audio: {e}"))?;
        stream.start_capture().map_err(|e| format!("Screen Recording permission is needed to hear the call ({e})"))?;
        Ok(stream)
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::AudioFn;
    use kaapi_core::meeting::Track;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::sync::Arc;

    /// Record the monitor of the default output with `parec` (PulseAudio and PipeWire both provide it).
    pub fn start(stop: Arc<AtomicBool>, on_audio: AudioFn) -> Result<(std::process::Child, std::thread::JoinHandle<()>), String> {
        let mut child = Command::new("parec")
            .args(["--device=@DEFAULT_MONITOR@", "--format=float32le", "--rate=16000", "--channels=1", "--raw", "--latency-msec=100"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Call audio needs `parec` (install pulseaudio-utils or pipewire-pulse): {e}"))?;
        let mut out = child.stdout.take().ok_or("parec has no output")?;
        let t = std::thread::Builder::new()
            .name("kaapi-meeting-them".into())
            .spawn(move || {
                let mut bytes = vec![0u8; 6400]; // 100 ms of f32 mono at 16 kHz
                while !stop.load(SeqCst) {
                    match out.read_exact(&mut bytes) {
                        Ok(()) => {
                            let chunk = bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                            on_audio(Track::Them, chunk);
                        }
                        Err(_) => break,
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok((child, t))
    }
}

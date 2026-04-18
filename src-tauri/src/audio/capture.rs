use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Sender, TrySendError};
use thiserror::Error;

use super::types::{AudioChunk, AudioFormat};

pub const CHANNEL_CAPACITY: usize = 256;

#[derive(Error, Debug)]
pub enum CaptureError {
    #[error("no default microphone device found")]
    NoMicDevice,
    #[error("no default output device found")]
    NoOutputDevice,
    #[error("could not query default mic config: {0}")]
    MicConfig(String),
    #[error("could not query default output config: {0}")]
    OutputConfig(String),
    #[error("could not build mic input stream: {0}")]
    BuildMicStream(#[from] cpal::BuildStreamError),
    #[error("could not play stream: {0}")]
    PlayStream(#[from] cpal::PlayStreamError),
    #[error("loopback capture not supported by this driver; wasapi fallback required: {0}")]
    LoopbackUnsupported(String),
}

pub struct CaptureHandles {
    _mic_stream: cpal::Stream,
    _loopback_stream: cpal::Stream,
    pub mic_format: AudioFormat,
    pub loopback_format: AudioFormat,
    pub drops_mic: Arc<AtomicU64>,
    pub drops_ref: Arc<AtomicU64>,
}

// cpal marks its Stream type `!Send` for cross-platform safety (some platforms
// require streams be dropped on the thread that created them). On Windows with
// WASAPI this is safe — streams can be dropped from any thread. We hold the
// streams only to keep them alive for the session and drop them on stop, so
// asserting Send/Sync here is sound for this target.
// SPEC-TODO: if we ever broaden beyond Windows, re-evaluate this.
unsafe impl Send for CaptureHandles {}
unsafe impl Sync for CaptureHandles {}

pub fn start_captures(
    mic_tx: Sender<AudioChunk>,
    ref_tx: Sender<AudioChunk>,
) -> Result<CaptureHandles, CaptureError> {
    let host = cpal::default_host();

    // --- Microphone ---
    let mic_device = host.default_input_device().ok_or(CaptureError::NoMicDevice)?;
    let mic_cfg = mic_device
        .default_input_config()
        .map_err(|e| CaptureError::MicConfig(e.to_string()))?;
    let mic_format = AudioFormat {
        sample_rate: mic_cfg.sample_rate().0,
        channels: mic_cfg.channels(),
    };
    tracing::info!(
        "mic device: {} @ {}Hz x{} ch",
        mic_device.name().unwrap_or_else(|_| "<unknown>".into()),
        mic_format.sample_rate,
        mic_format.channels
    );

    let drops_mic = Arc::new(AtomicU64::new(0));
    let mic_stream = build_mic_stream(&mic_device, mic_cfg, mic_tx, drops_mic.clone(), mic_format)?;

    // --- Loopback (default output as input) ---
    let out_device = host
        .default_output_device()
        .ok_or(CaptureError::NoOutputDevice)?;
    let out_cfg = out_device
        .default_output_config()
        .map_err(|e| CaptureError::OutputConfig(e.to_string()))?;
    let loopback_format = AudioFormat {
        sample_rate: out_cfg.sample_rate().0,
        channels: out_cfg.channels(),
    };
    tracing::info!(
        "loopback device: {} @ {}Hz x{} ch",
        out_device.name().unwrap_or_else(|_| "<unknown>".into()),
        loopback_format.sample_rate,
        loopback_format.channels
    );

    let drops_ref = Arc::new(AtomicU64::new(0));
    let loopback_stream = match build_loopback_stream(
        &out_device,
        out_cfg.clone(),
        ref_tx.clone(),
        drops_ref.clone(),
        loopback_format,
    ) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("cpal loopback failed, trying wasapi fallback: {e}");
            start_loopback_wasapi_fallback(ref_tx, drops_ref.clone(), loopback_format)?
        }
    };

    mic_stream.play()?;
    loopback_stream.play()?;

    Ok(CaptureHandles {
        _mic_stream: mic_stream,
        _loopback_stream: loopback_stream,
        mic_format,
        loopback_format,
        drops_mic,
        drops_ref,
    })
}

fn build_mic_stream(
    device: &cpal::Device,
    cfg: cpal::SupportedStreamConfig,
    tx: Sender<AudioChunk>,
    drops: Arc<AtomicU64>,
    fmt: AudioFormat,
) -> Result<cpal::Stream, CaptureError> {
    let sample_format = cfg.sample_format();
    let stream_cfg: cpal::StreamConfig = cfg.into();

    let err_fn = |err| tracing::error!("mic stream error: {err}");

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &stream_cfg,
            move |data: &[f32], _| forward_samples(data, &tx, &drops, fmt, "mic"),
            err_fn,
            None,
        )?,
        cpal::SampleFormat::I16 => device.build_input_stream(
            &stream_cfg,
            move |data: &[i16], _| {
                let buf: Vec<f32> = data.iter().map(|&s| s as f32 / 32_768.0).collect();
                forward_samples(&buf, &tx, &drops, fmt, "mic");
            },
            err_fn,
            None,
        )?,
        cpal::SampleFormat::U16 => device.build_input_stream(
            &stream_cfg,
            move |data: &[u16], _| {
                let buf: Vec<f32> = data
                    .iter()
                    .map(|&s| (s as f32 - 32_768.0) / 32_768.0)
                    .collect();
                forward_samples(&buf, &tx, &drops, fmt, "mic");
            },
            err_fn,
            None,
        )?,
        other => {
            return Err(CaptureError::MicConfig(format!(
                "unsupported sample format: {other:?}"
            )))
        }
    };

    Ok(stream)
}

fn build_loopback_stream(
    device: &cpal::Device,
    cfg: cpal::SupportedStreamConfig,
    tx: Sender<AudioChunk>,
    drops: Arc<AtomicU64>,
    fmt: AudioFormat,
) -> Result<cpal::Stream, CaptureError> {
    let sample_format = cfg.sample_format();
    let stream_cfg: cpal::StreamConfig = cfg.into();

    let err_fn = |err| tracing::error!("loopback stream error: {err}");

    // cpal on Windows supports building an *input* stream on an output device, which
    // is effectively loopback. Some drivers fail here — callers fall back to wasapi.
    let stream = match sample_format {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &stream_cfg,
            move |data: &[f32], _| forward_samples(data, &tx, &drops, fmt, "ref"),
            err_fn,
            None,
        )?,
        cpal::SampleFormat::I16 => device.build_input_stream(
            &stream_cfg,
            move |data: &[i16], _| {
                let buf: Vec<f32> = data.iter().map(|&s| s as f32 / 32_768.0).collect();
                forward_samples(&buf, &tx, &drops, fmt, "ref");
            },
            err_fn,
            None,
        )?,
        cpal::SampleFormat::U16 => device.build_input_stream(
            &stream_cfg,
            move |data: &[u16], _| {
                let buf: Vec<f32> = data
                    .iter()
                    .map(|&s| (s as f32 - 32_768.0) / 32_768.0)
                    .collect();
                forward_samples(&buf, &tx, &drops, fmt, "ref");
            },
            err_fn,
            None,
        )?,
        other => {
            return Err(CaptureError::LoopbackUnsupported(format!(
                "unsupported sample format: {other:?}"
            )))
        }
    };

    Ok(stream)
}

fn forward_samples(
    data: &[f32],
    tx: &Sender<AudioChunk>,
    drops: &AtomicU64,
    fmt: AudioFormat,
    label: &'static str,
) {
    let chunk = AudioChunk {
        samples: data.to_vec(),
        captured_at: Instant::now(),
        channels: fmt.channels,
        sample_rate: fmt.sample_rate,
    };
    match tx.try_send(chunk) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            let n = drops.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 50 == 0 {
                tracing::warn!("{label} capture: dropped {n} chunks (channel full)");
            }
        }
        Err(TrySendError::Disconnected(_)) => {
            // Receiver closed — session is shutting down; stop logging noise.
        }
    }
}

/// Fallback that uses the `wasapi` crate directly with `initialize_capture(loopback=true)`.
/// This is only needed when cpal can't open the default output device as an input stream
/// (seen on some Realtek drivers).
///
/// SPEC-TODO: implement a real wasapi-backed loopback capture here. The scaffold below
/// always returns `LoopbackUnsupported` so we surface an actionable error; real users
/// exercising this path will see the warning in logs.
pub fn start_loopback_wasapi_fallback(
    _tx: Sender<AudioChunk>,
    _drops: Arc<AtomicU64>,
    _fmt: AudioFormat,
) -> Result<cpal::Stream, CaptureError> {
    Err(CaptureError::LoopbackUnsupported(
        "wasapi fallback not yet implemented — see SPEC §15.1".into(),
    ))
}

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, TrySendError};
use parking_lot::Mutex;
use thiserror::Error;

use super::resample::{downmix_to_mono, ResamplerToFortyEight};
use super::types::{AudioChunk, ProcessedFrame};

/// 10ms @ 48kHz = 480 mono samples. This is the atomic unit AEC3 expects.
pub const FRAME_SAMPLES_48K: usize = 480;

#[derive(Error, Debug)]
pub enum AecError {
    #[error("failed to construct resampler: {0}")]
    Resampler(String),
    #[error("aec3 construction failed: {0}")]
    Construct(String),
    #[error("aec3 process failed: {0}")]
    Process(String),
}

#[derive(Debug, Clone, Copy)]
pub struct AecConfig {
    pub enabled: bool,
}

impl Default for AecConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Default)]
pub struct AecMetrics {
    pub erle_db: Mutex<f32>,
    pub frame_drops_mic: AtomicU64,
    pub frame_drops_ref: AtomicU64,
    pub qpc_drift_ms: Mutex<f32>,
    /// Rolling RMS of the most recent cleaned mic frame, in dBFS (0 = full scale,
    /// typical speech ~ -30..-12, silence ~ -60 or below).
    pub audio_level_mic_db: Mutex<f32>,
    pub audio_level_ref_db: Mutex<f32>,
}

fn rms_dbfs(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -60.0;
    }
    let mut sum = 0f64;
    for &s in samples {
        sum += (s as f64) * (s as f64);
    }
    let rms = (sum / samples.len() as f64).sqrt();
    if rms < 1e-6 {
        -60.0
    } else {
        (20.0 * rms.log10()).clamp(-60.0, 0.0) as f32
    }
}

pub fn spawn_aec_thread(
    mic_rx: Receiver<AudioChunk>,
    ref_rx: Receiver<AudioChunk>,
    clean_mic_tx: Sender<ProcessedFrame>,
    ref_stt_tx: Sender<ProcessedFrame>,
    config: AecConfig,
    metrics: Arc<AecMetrics>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<Result<(), AecError>> {
    thread::Builder::new()
        .name("aec-pipeline".into())
        .spawn(move || {
            run_aec_loop(
                mic_rx,
                ref_rx,
                clean_mic_tx,
                ref_stt_tx,
                config,
                metrics,
                stop,
            )
        })
        .expect("spawning aec thread")
}

fn run_aec_loop(
    mic_rx: Receiver<AudioChunk>,
    ref_rx: Receiver<AudioChunk>,
    clean_mic_tx: Sender<ProcessedFrame>,
    ref_stt_tx: Sender<ProcessedFrame>,
    config: AecConfig,
    metrics: Arc<AecMetrics>,
    stop: Arc<AtomicBool>,
) -> Result<(), AecError> {
    let session_start = Instant::now();
    let mut aec = build_aec(config.enabled)?;

    // Resamplers get constructed lazily once we see the first chunk and know the
    // native sample rate.
    let mut mic_resampler: Option<ResamplerToFortyEight> = None;
    let mut ref_resampler: Option<ResamplerToFortyEight> = None;

    let mut mic_buf: Vec<f32> = Vec::with_capacity(FRAME_SAMPLES_48K * 8);
    let mut ref_buf: Vec<f32> = Vec::with_capacity(FRAME_SAMPLES_48K * 8);

    let mut last_erle_sample = Instant::now();
    let mut low_erle_started: Option<Instant> = None;

    while !stop.load(Ordering::Relaxed) {
        // Drain both channels opportunistically.
        while let Ok(chunk) = mic_rx.try_recv() {
            let mono = if chunk.channels > 1 {
                downmix_to_mono(&chunk.samples, chunk.channels)
            } else {
                chunk.samples
            };
            let resampler = mic_resampler
                .get_or_insert_with(|| ResamplerToFortyEight::new(chunk.sample_rate).unwrap());
            let resampled = resampler.process(&mono);
            mic_buf.extend(resampled);
        }
        while let Ok(chunk) = ref_rx.try_recv() {
            let mono = if chunk.channels > 1 {
                downmix_to_mono(&chunk.samples, chunk.channels)
            } else {
                chunk.samples
            };
            let resampler = ref_resampler
                .get_or_insert_with(|| ResamplerToFortyEight::new(chunk.sample_rate).unwrap());
            let resampled = resampler.process(&mono);
            ref_buf.extend(resampled);
        }

        let mut did_work = false;

        // Mic frames drive the STT pipeline for the local speaker. Don't require a
        // reference frame to be available — if the loopback device is silent, we
        // substitute zeros and keep the mic transcription flowing.
        while mic_buf.len() >= FRAME_SAMPLES_48K {
            did_work = true;

            let (ref_frame, have_ref) = if ref_buf.len() >= FRAME_SAMPLES_48K {
                (ref_buf.drain(..FRAME_SAMPLES_48K).collect::<Vec<f32>>(), true)
            } else {
                (vec![0.0f32; FRAME_SAMPLES_48K], false)
            };
            let mut mic_frame: Vec<f32> = mic_buf.drain(..FRAME_SAMPLES_48K).collect();

            *metrics.audio_level_mic_db.lock() = rms_dbfs(&mic_frame);
            if have_ref {
                *metrics.audio_level_ref_db.lock() = rms_dbfs(&ref_frame);
            }

            if config.enabled {
                aec.process_render_frame(&ref_frame);
                aec.process_capture_frame_in_place(&mut mic_frame);
            }

            let offset_ms = session_start.elapsed().as_millis() as u64;

            try_send_frame(
                &clean_mic_tx,
                ProcessedFrame {
                    samples_48k_mono: mic_frame,
                    session_offset_ms: offset_ms,
                },
                &metrics.frame_drops_mic,
                "clean-mic",
            );
            if have_ref {
                try_send_frame(
                    &ref_stt_tx,
                    ProcessedFrame {
                        samples_48k_mono: ref_frame,
                        session_offset_ms: offset_ms,
                    },
                    &metrics.frame_drops_ref,
                    "ref-stt",
                );
            }

            if last_erle_sample.elapsed() >= Duration::from_secs(1) {
                last_erle_sample = Instant::now();
                let erle = aec.erle_db();
                *metrics.erle_db.lock() = erle;
                if config.enabled && erle < 6.0 {
                    let started = low_erle_started.get_or_insert_with(Instant::now);
                    if started.elapsed() >= Duration::from_secs(10) {
                        tracing::warn!(
                            "ERLE < 6 dB for >10s (currently {erle:.1}); echo may be audible"
                        );
                    }
                } else {
                    low_erle_started = None;
                }
            }
        }

        // Feed the ref STT continuously regardless of mic activity. This matters when
        // mic is muted or silent — we still want diarization on remote-speaker audio.
        while ref_buf.len() >= FRAME_SAMPLES_48K {
            did_work = true;
            let ref_frame: Vec<f32> = ref_buf.drain(..FRAME_SAMPLES_48K).collect();
            *metrics.audio_level_ref_db.lock() = rms_dbfs(&ref_frame);
            let offset_ms = session_start.elapsed().as_millis() as u64;
            try_send_frame(
                &ref_stt_tx,
                ProcessedFrame {
                    samples_48k_mono: ref_frame,
                    session_offset_ms: offset_ms,
                },
                &metrics.frame_drops_ref,
                "ref-stt",
            );
        }

        if !did_work {
            thread::sleep(Duration::from_millis(2));
        }
    }

    // Drain tail: up to 100ms of mic audio even if no ref is present — flush to STT.
    let mut drained = 0usize;
    while mic_buf.len() >= FRAME_SAMPLES_48K && drained < 10 {
        let mic_frame: Vec<f32> = mic_buf.drain(..FRAME_SAMPLES_48K).collect();
        let offset_ms = session_start.elapsed().as_millis() as u64;
        let _ = clean_mic_tx.try_send(ProcessedFrame {
            samples_48k_mono: mic_frame,
            session_offset_ms: offset_ms,
        });
        drained += 1;
    }

    Ok(())
}

fn try_send_frame(
    tx: &Sender<ProcessedFrame>,
    frame: ProcessedFrame,
    counter: &AtomicU64,
    label: &'static str,
) {
    match tx.try_send(frame) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            let n = counter.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 50 == 0 {
                tracing::warn!("{label} pipeline dropped {n} frames (consumer lagging)");
            }
        }
        Err(TrySendError::Disconnected(_)) => {}
    }
}

// --- AEC engine ----------------------------------------------------------------------
//
// SPEC-TODO: wire up a real AEC3 implementation. The `aec3` crate on crates.io has
// a different public API than what SPEC §3 described (no `VoipAec3`/`VoipAec3Config`
// at the crate root). Until someone swaps in the correct API, this engine is a
// passthrough — no echo cancellation actually happens. The pipeline is otherwise
// fully wired (10ms cadence, render-then-capture ordering, ERLE metric stubbed),
// so dropping in a real engine only requires replacing the three methods below.

struct AecEngine {
    enabled: bool,
}

impl AecEngine {
    fn process_render_frame(&mut self, _frame: &[f32]) {
        // no-op passthrough
    }

    fn process_capture_frame_in_place(&mut self, _frame: &mut [f32]) {
        // no-op passthrough
    }

    fn erle_db(&self) -> f32 {
        // 0 dB is a safe "no cancellation happening" signal.
        0.0
    }

    #[allow(dead_code)]
    fn enabled(&self) -> bool {
        self.enabled
    }
}

fn build_aec(enabled: bool) -> Result<AecEngine, AecError> {
    Ok(AecEngine { enabled })
}

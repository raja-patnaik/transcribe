use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chrono::Utc;
use crossbeam_channel as xchan;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

use crate::audio::aec::{spawn_aec_thread, AecConfig, AecMetrics};
use crate::audio::capture::{start_captures, CaptureHandles, CHANNEL_CAPACITY};
use crate::audio::resample::Resampler48to16;
use crate::audio::{AudioChunk, ProcessedFrame};
use crate::dto::SessionStateDto;
use crate::storage::{NewSession, SessionId, Storage};
use crate::stt::{SpeakerId, StreamConfig, SttProvider};

use super::aggregator::{spawn_aggregator, AggregatorHandle};
use super::SessionError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Starting,
    Recording,
    Paused,
    Stopping,
}

impl SessionState {
    pub fn as_str(self) -> &'static str {
        match self {
            SessionState::Idle => "idle",
            SessionState::Starting => "starting",
            SessionState::Recording => "recording",
            SessionState::Paused => "paused",
            SessionState::Stopping => "stopping",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
struct SessionStartedPayload {
    pub session_id: String,
    pub started_at: i64,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct SessionEndedPayload {
    pub session_id: String,
    pub ended_at: i64,
    pub duration_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
struct SessionErrorPayload {
    pub session_id: Option<String>,
    pub message: String,
}

pub struct SessionManager {
    stt: Arc<dyn SttProvider>,
    storage: Arc<Storage>,
    app_handle: AppHandle,
    inner: Mutex<Option<ActiveSession>>,
    state: RwLock<SessionState>,
    metrics: Arc<AecMetrics>,
    stt_mic_connected: Arc<AtomicBool>,
    stt_ref_connected: Arc<AtomicBool>,
    rename_maps: RwLock<HashMap<String, Arc<RwLock<HashMap<String, String>>>>>,
}

struct ActiveSession {
    id: SessionId,
    title: Option<String>,
    started_at_ms: i64,
    started_at_instant: Instant,
    stop_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    _capture: CaptureHandles,
    aec_handle: Option<JoinHandle<Result<(), crate::audio::aec::AecError>>>,
    mic_stt_shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    ref_stt_shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    aggregator: AggregatorHandle,
}

impl SessionManager {
    pub fn new(
        stt: Arc<dyn SttProvider>,
        storage: Arc<Storage>,
        app_handle: AppHandle,
    ) -> Self {
        Self {
            stt,
            storage,
            app_handle,
            inner: Mutex::new(None),
            state: RwLock::new(SessionState::Idle),
            metrics: Arc::new(AecMetrics::default()),
            stt_mic_connected: Arc::new(AtomicBool::new(false)),
            stt_ref_connected: Arc::new(AtomicBool::new(false)),
            rename_maps: RwLock::new(HashMap::new()),
        }
    }

    pub fn state(&self) -> SessionState {
        *self.state.read()
    }

    pub fn state_dto(&self) -> SessionStateDto {
        let state = self.state();
        let inner = self.inner.lock();
        let (session_id, started_at, title) = match inner.as_ref() {
            Some(s) => (Some(s.id.clone()), Some(s.started_at_ms), s.title.clone()),
            None => (None, None, None),
        };
        SessionStateDto {
            state: state.as_str().into(),
            session_id,
            started_at,
            title,
        }
    }

    pub fn metrics(&self) -> Arc<AecMetrics> {
        self.metrics.clone()
    }

    pub fn stt_mic_connected(&self) -> bool {
        self.stt_mic_connected.load(Ordering::Relaxed)
    }

    pub fn stt_ref_connected(&self) -> bool {
        self.stt_ref_connected.load(Ordering::Relaxed)
    }

    pub fn current_session_id(&self) -> Option<SessionId> {
        self.inner.lock().as_ref().map(|s| s.id.clone())
    }

    pub async fn start(
        &self,
        title: Option<String>,
        language: String,
        aec_enabled: bool,
    ) -> Result<SessionId, SessionError> {
        {
            let current = *self.state.read();
            if current != SessionState::Idle {
                return Err(SessionError::AlreadyRunning);
            }
        }
        *self.state.write() = SessionState::Starting;

        let session_id = Uuid::new_v4().to_string();
        let started_at_ms = Utc::now().timestamp_millis();

        self.storage.create_session(&NewSession {
            id: session_id.clone(),
            title: title.clone(),
            language: language.clone(),
            aec_enabled,
            stt_provider: "azure".into(),
        })?;

        let (mic_tx, mic_rx) = xchan::bounded::<AudioChunk>(CHANNEL_CAPACITY);
        let (ref_tx, ref_rx) = xchan::bounded::<AudioChunk>(CHANNEL_CAPACITY);
        let (clean_mic_tx, clean_mic_rx) = xchan::bounded::<ProcessedFrame>(CHANNEL_CAPACITY);
        let (ref_stt_tx, ref_stt_rx) = xchan::bounded::<ProcessedFrame>(CHANNEL_CAPACITY);

        let capture = start_captures(mic_tx, ref_tx)?;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let paused_flag = Arc::new(AtomicBool::new(false));

        let aec_handle = spawn_aec_thread(
            mic_rx,
            ref_rx,
            clean_mic_tx,
            ref_stt_tx,
            AecConfig { enabled: aec_enabled },
            self.metrics.clone(),
            stop_flag.clone(),
        );

        let rename_map: Arc<RwLock<HashMap<String, String>>> =
            Arc::new(RwLock::new(HashMap::new()));
        self.rename_maps
            .write()
            .insert(session_id.clone(), rename_map.clone());

        let aggregator = spawn_aggregator(
            session_id.clone(),
            self.storage.clone(),
            self.app_handle.clone(),
            rename_map.clone(),
        );

        // Start STT for mic (no diarization, labeled "You").
        let mic_stream_config = StreamConfig {
            sample_rate_hz: 16_000,
            channels: 1,
            language: language.clone(),
            diarization: false,
            speaker_label_hint: "You".into(),
        };
        let mic_sst_stream = match self.stt.start_stream(mic_stream_config).await {
            Ok(s) => {
                self.stt_mic_connected.store(true, Ordering::Relaxed);
                Some(s)
            }
            Err(e) => {
                tracing::error!("failed to start mic STT: {e}");
                self.stt_mic_connected.store(false, Ordering::Relaxed);
                None
            }
        };

        let ref_stream_config = StreamConfig {
            sample_rate_hz: 16_000,
            channels: 1,
            language,
            diarization: true,
            speaker_label_hint: "Guest".into(),
        };
        let ref_sst_stream = match self.stt.start_stream(ref_stream_config).await {
            Ok(s) => {
                self.stt_ref_connected.store(true, Ordering::Relaxed);
                Some(s)
            }
            Err(e) => {
                tracing::error!("failed to start ref STT: {e}");
                self.stt_ref_connected.store(false, Ordering::Relaxed);
                None
            }
        };

        // Spawn tasks that feed STT and forward its events to the aggregator.
        let mic_shutdown = match mic_sst_stream {
            Some(s) => {
                spawn_stt_pump(
                    clean_mic_rx,
                    s.audio_tx,
                    s.events_rx,
                    aggregator.events_tx.clone(),
                    SpeakerId::You,
                    paused_flag.clone(),
                );
                Some(s.shutdown)
            }
            None => {
                // Drain the channel in a background task so capture doesn't back up.
                spawn_drain(clean_mic_rx);
                None
            }
        };

        let ref_shutdown = match ref_sst_stream {
            Some(s) => {
                spawn_stt_pump(
                    ref_stt_rx,
                    s.audio_tx,
                    s.events_rx,
                    aggregator.events_tx.clone(),
                    SpeakerId::Unknown,
                    paused_flag.clone(),
                );
                Some(s.shutdown)
            }
            None => {
                spawn_drain(ref_stt_rx);
                None
            }
        };

        *self.inner.lock() = Some(ActiveSession {
            id: session_id.clone(),
            title: title.clone(),
            started_at_ms,
            started_at_instant: Instant::now(),
            stop_flag,
            paused_flag,
            _capture: capture,
            aec_handle: Some(aec_handle),
            mic_stt_shutdown: mic_shutdown,
            ref_stt_shutdown: ref_shutdown,
            aggregator,
        });
        *self.state.write() = SessionState::Recording;

        let _ = self.app_handle.emit(
            "session-started",
            SessionStartedPayload {
                session_id: session_id.clone(),
                started_at: started_at_ms,
                title,
            },
        );

        Ok(session_id)
    }

    pub async fn stop(&self) -> Result<(), SessionError> {
        *self.state.write() = SessionState::Stopping;

        let mut guard = self.inner.lock();
        let active = guard.take().ok_or(SessionError::NoActive)?;

        active.stop_flag.store(true, Ordering::Relaxed);
        if let Some(tx) = active.mic_stt_shutdown {
            let _ = tx.send(());
        }
        if let Some(tx) = active.ref_stt_shutdown {
            let _ = tx.send(());
        }

        // Wait (with timeout) for AEC thread to finish.
        if let Some(handle) = active.aec_handle {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !handle.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
            if handle.is_finished() {
                match handle.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => tracing::warn!("aec thread error: {e}"),
                    Err(_) => tracing::warn!("aec thread panicked"),
                }
            } else {
                tracing::warn!("aec thread did not finish within timeout");
            }
        }

        // The aggregator shuts down when its event sender is dropped.
        drop(active.aggregator);

        let ended_at_ms = Utc::now().timestamp_millis();
        let duration_ms = active.started_at_instant.elapsed().as_millis() as i64;

        self.storage.finalize_session(&active.id, ended_at_ms)?;
        self.stt_mic_connected.store(false, Ordering::Relaxed);
        self.stt_ref_connected.store(false, Ordering::Relaxed);

        let _ = self.app_handle.emit(
            "session-ended",
            SessionEndedPayload {
                session_id: active.id.clone(),
                ended_at: ended_at_ms,
                duration_ms,
            },
        );

        *self.state.write() = SessionState::Idle;
        Ok(())
    }

    pub async fn pause(&self) -> Result<(), SessionError> {
        let guard = self.inner.lock();
        let active = guard.as_ref().ok_or(SessionError::NoActive)?;
        active.paused_flag.store(true, Ordering::Relaxed);
        *self.state.write() = SessionState::Paused;
        Ok(())
    }

    pub async fn resume(&self) -> Result<(), SessionError> {
        let guard = self.inner.lock();
        let active = guard.as_ref().ok_or(SessionError::NoActive)?;
        active.paused_flag.store(false, Ordering::Relaxed);
        *self.state.write() = SessionState::Recording;
        Ok(())
    }

    pub async fn rename_speaker(
        &self,
        session_id: &str,
        from: &str,
        to: &str,
    ) -> Result<usize, SessionError> {
        if let Some(map) = self.rename_maps.read().get(session_id) {
            map.write().insert(from.into(), to.into());
        }
        let n = self.storage.rename_speaker(&session_id.into(), from, to)?;
        let _ = self.app_handle.emit(
            "transcript-speaker-rename",
            super::aggregator::RenamePayload {
                old: from.into(),
                new: to.into(),
            },
        );
        Ok(n)
    }

    pub fn emit_error(&self, message: String) {
        let session_id = self.inner.lock().as_ref().map(|s| s.id.clone());
        let _ = self.app_handle.emit(
            "session-error",
            SessionErrorPayload {
                session_id,
                message,
            },
        );
    }
}

fn spawn_drain(rx: xchan::Receiver<ProcessedFrame>) {
    std::thread::Builder::new()
        .name("stt-drain".into())
        .spawn(move || {
            while let Ok(_) = rx.recv() {
                // Drop frames silently; STT wasn't available.
            }
        })
        .ok();
}

fn spawn_stt_pump(
    audio_rx: xchan::Receiver<ProcessedFrame>,
    stt_audio_tx: tokio::sync::mpsc::Sender<Vec<i16>>,
    mut events_rx: tokio::sync::mpsc::Receiver<crate::stt::TranscriptEvent>,
    aggregator_tx: tokio::sync::mpsc::Sender<crate::stt::TranscriptEvent>,
    _fallback_speaker: SpeakerId,
    paused_flag: Arc<AtomicBool>,
) {
    // Audio forwarder — blocking recv in a dedicated thread, resample 48k → 16k, batch 100ms.
    let stt_audio_tx_clone = stt_audio_tx.clone();
    let paused = paused_flag.clone();
    std::thread::Builder::new()
        .name("stt-audio-forward".into())
        .spawn(move || {
            let mut resampler = match Resampler48to16::new() {
                Ok(r) => r,
                Err(e) => {
                    tracing::error!("resampler init failed: {e}");
                    return;
                }
            };
            let mut pcm_buf: Vec<i16> = Vec::with_capacity(3200);
            // 1600 samples @16k = 100ms — Azure's preferred granularity.
            let chunk_out = 1600;

            while let Ok(frame) = audio_rx.recv() {
                if paused.load(Ordering::Relaxed) {
                    continue;
                }
                let pcm = resampler.process(&frame.samples_48k_mono);
                pcm_buf.extend(pcm);
                while pcm_buf.len() >= chunk_out {
                    let send: Vec<i16> = pcm_buf.drain(..chunk_out).collect();
                    if stt_audio_tx_clone.blocking_send(send).is_err() {
                        return;
                    }
                }
            }
        })
        .ok();

    // Event forwarder: STT events → aggregator.
    tokio::spawn(async move {
        while let Some(ev) = events_rx.recv().await {
            if paused_flag.load(Ordering::Relaxed) {
                continue;
            }
            if aggregator_tx.send(ev).await.is_err() {
                break;
            }
        }
    });
}

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::audio::StreamKind;
use crate::storage::{SessionId, Storage, TranscriptLine};
use crate::stt::TranscriptEvent;

#[derive(Debug, Clone, Serialize)]
pub struct PartialEventPayload {
    pub stream: &'static str,
    pub text: String,
    pub speaker: String,
    pub offset_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FinalEventPayload {
    pub id: String,
    pub stream: &'static str,
    pub text: String,
    pub speaker: String,
    pub offset_ms: u64,
    pub confidence: Option<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenamePayload {
    pub old: String,
    pub new: String,
}

pub struct AggregatorHandle {
    pub events_tx: mpsc::Sender<TranscriptEvent>,
}

pub fn spawn_aggregator(
    session_id: SessionId,
    storage: Arc<Storage>,
    app_handle: AppHandle,
    rename_map: Arc<parking_lot::RwLock<HashMap<String, String>>>,
) -> AggregatorHandle {
    let (events_tx, mut events_rx) = mpsc::channel::<TranscriptEvent>(512);

    tokio::spawn(async move {
        let mut pending_writes: Vec<TranscriptLine> = Vec::new();
        let mut flush_timer = tokio::time::interval(Duration::from_secs(5));

        loop {
            tokio::select! {
                maybe_ev = events_rx.recv() => {
                    let Some(ev) = maybe_ev else { break; };
                    handle_event(
                        ev,
                        &session_id,
                        &storage,
                        &app_handle,
                        &rename_map,
                        &mut pending_writes,
                    );
                }
                _ = flush_timer.tick() => {
                    flush_pending(&storage, &mut pending_writes);
                }
            }
        }

        // Drain remaining events and flush on shutdown.
        while let Ok(ev) = events_rx.try_recv() {
            handle_event(
                ev,
                &session_id,
                &storage,
                &app_handle,
                &rename_map,
                &mut pending_writes,
            );
        }
        flush_pending(&storage, &mut pending_writes);
    });

    AggregatorHandle { events_tx }
}

fn handle_event(
    ev: TranscriptEvent,
    session_id: &SessionId,
    storage: &Arc<Storage>,
    app_handle: &AppHandle,
    rename_map: &Arc<parking_lot::RwLock<HashMap<String, String>>>,
    pending_writes: &mut Vec<TranscriptLine>,
) {
    let stream = ev.source_stream.as_str();
    let raw_label = ev.speaker.display_label();
    let speaker = rename_map
        .read()
        .get(&raw_label)
        .cloned()
        .unwrap_or(raw_label);

    if ev.is_final {
        let id = Uuid::new_v4().to_string();
        let line = TranscriptLine {
            id: id.clone(),
            session_id: session_id.clone(),
            offset_ms: ev.session_offset_ms as i64,
            stream: stream.into(),
            speaker: speaker.clone(),
            text: ev.text.clone(),
            confidence: ev.confidence,
        };
        // Best-effort immediate write; also buffer for batched flush.
        if let Err(e) = storage.insert_line(&line) {
            tracing::warn!("insert_line failed: {e}");
            pending_writes.push(line.clone());
        }
        let payload = FinalEventPayload {
            id,
            stream: static_stream(ev.source_stream),
            text: ev.text,
            speaker,
            offset_ms: ev.session_offset_ms,
            confidence: ev.confidence,
        };
        let _ = app_handle.emit("transcript-final", payload);
    } else {
        let payload = PartialEventPayload {
            stream: static_stream(ev.source_stream),
            text: ev.text,
            speaker,
            offset_ms: ev.session_offset_ms,
        };
        let _ = app_handle.emit("transcript-partial", payload);
    }
}

fn flush_pending(storage: &Arc<Storage>, pending: &mut Vec<TranscriptLine>) {
    if pending.is_empty() {
        return;
    }
    let mut keep = Vec::new();
    for line in pending.drain(..) {
        if let Err(e) = storage.insert_line(&line) {
            tracing::warn!("retry insert_line failed: {e}");
            keep.push(line);
        }
    }
    *pending = keep;
}

fn static_stream(kind: StreamKind) -> &'static str {
    match kind {
        StreamKind::Mic => "mic",
        StreamKind::Reference => "ref",
    }
}

#[cfg(test)]
mod tests {
    use crate::stt::SpeakerId;

    #[test]
    fn speaker_id_display_labels() {
        assert_eq!(SpeakerId::You.display_label(), "You");
        assert_eq!(SpeakerId::Guest(3).display_label(), "Guest-3");
        assert_eq!(SpeakerId::Unknown.display_label(), "Unknown");
    }
}

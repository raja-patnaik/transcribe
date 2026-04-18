use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

use crate::audio::StreamKind;

use super::provider::{SttProvider, SttStream};
use super::types::{SpeakerId, StreamConfig, TranscriptEvent};
use super::SttError;

/// Azure-issued bearer tokens last 10 minutes; refresh 1 minute before expiry.
const TOKEN_LIFETIME: Duration = Duration::from_secs(9 * 60);

pub struct AzureSttProvider {
    key: Option<SecretString>,
    region: String,
    token_cache: Arc<Mutex<Option<CachedToken>>>,
}

struct CachedToken {
    token: String,
    fetched_at: Instant,
}

impl AzureSttProvider {
    pub fn new(key: SecretString, region: String) -> Self {
        Self {
            key: Some(key),
            region,
            token_cache: Arc::new(Mutex::new(None)),
        }
    }

    pub fn uninitialized() -> Self {
        Self {
            key: None,
            region: String::new(),
            token_cache: Arc::new(Mutex::new(None)),
        }
    }

    async fn fetch_token(&self) -> Result<String, SttError> {
        let key = self.key.as_ref().ok_or(SttError::NotConfigured)?;

        if let Some(cached) = self.token_cache.lock().as_ref() {
            if cached.fetched_at.elapsed() < TOKEN_LIFETIME {
                return Ok(cached.token.clone());
            }
        }

        let url = format!(
            "https://{}.api.cognitive.microsoft.com/sts/v1.0/issueToken",
            self.region
        );
        let client = reqwest::Client::new();
        let resp = client
            .post(&url)
            .header("Ocp-Apim-Subscription-Key", key.expose_secret())
            .header("Content-Length", "0")
            .send()
            .await
            .map_err(|e| SttError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(SttError::Auth(format!(
                "issueToken returned {}",
                resp.status()
            )));
        }

        let token = resp
            .text()
            .await
            .map_err(|e| SttError::Network(e.to_string()))?;

        *self.token_cache.lock() = Some(CachedToken {
            token: token.clone(),
            fetched_at: Instant::now(),
        });

        Ok(token)
    }
}

#[async_trait]
impl SttProvider for AzureSttProvider {
    async fn start_stream(&self, config: StreamConfig) -> Result<SttStream, SttError> {
        if self.key.is_none() {
            return Err(SttError::NotConfigured);
        }
        let token = self.fetch_token().await?;
        let region = self.region.clone();

        let (audio_tx, audio_rx) = mpsc::channel::<Vec<i16>>(128);
        let (events_tx, events_rx) = mpsc::channel::<TranscriptEvent>(256);
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

        tokio::spawn(run_session(
            region,
            token,
            config,
            audio_rx,
            events_tx,
            shutdown_rx,
        ));

        Ok(SttStream {
            audio_tx,
            events_rx,
            shutdown: shutdown_tx,
        })
    }
}

async fn run_session(
    region: String,
    token: String,
    config: StreamConfig,
    mut audio_rx: mpsc::Receiver<Vec<i16>>,
    events_tx: mpsc::Sender<TranscriptEvent>,
    mut shutdown_rx: oneshot::Receiver<()>,
) {
    // Pending audio that came in while we were reconnecting. Capped at ~3s worth.
    let mut pending: VecDeque<Vec<i16>> = VecDeque::new();
    let max_pending_samples: usize = (config.sample_rate_hz as usize) * 3;

    let session_start = Instant::now();
    let stream_kind = if config.diarization {
        StreamKind::Reference
    } else {
        StreamKind::Mic
    };

    // Stable across reconnects — Azure's diarizer uses this to correlate speaker
    // identities with the same logical audio session. Bytes sent across all
    // reconnects drive audioOffsetMs so the service knows where the new connection
    // picks up in the stream.
    let audio_session_id = Uuid::new_v4().simple().to_string();
    let mut total_samples_sent: u64 = 0;

    loop {
        // One X-RequestId per connection attempt. Azure uses this to correlate
        // speech.config with all subsequent audio frames and response messages.
        let request_id = Uuid::new_v4().simple().to_string();

        let audio_offset_ms =
            (total_samples_sent * 1000) / (config.sample_rate_hz as u64).max(1);
        let connect_res =
            open_connection(&region, &token, &config, &request_id, &audio_session_id, audio_offset_ms).await;
        match connect_res {
            Ok(mut ws) => {
                tracing::info!("azure stt connected ({:?})", stream_kind);
                let mut is_first_audio_frame = true;

                // Flush buffered audio first.
                let mut flush_ok = true;
                while let Some(chunk) = pending.pop_front() {
                    let samples_in_chunk = chunk.len() as u64;
                    let msg = build_audio_message(
                        &chunk,
                        config.sample_rate_hz,
                        &request_id,
                        is_first_audio_frame,
                    );
                    is_first_audio_frame = false;
                    if let Err(e) = ws.send(msg).await {
                        tracing::warn!("flushing pending audio failed: {e}");
                        pending.push_front(chunk);
                        flush_ok = false;
                        break;
                    }
                    total_samples_sent = total_samples_sent.saturating_add(samples_in_chunk);
                }
                if !flush_ok {
                    continue;
                }

                // Main loop: read messages, forward audio, handle shutdown.
                let close_reason = loop {
                    tokio::select! {
                        _ = &mut shutdown_rx => {
                            let _ = ws.send(Message::Close(None)).await;
                            break CloseReason::Shutdown;
                        }
                        chunk = audio_rx.recv() => {
                            let Some(chunk) = chunk else { break CloseReason::Shutdown; };
                            let samples_in_chunk = chunk.len() as u64;
                            let msg = build_audio_message(
                                &chunk,
                                config.sample_rate_hz,
                                &request_id,
                                is_first_audio_frame,
                            );
                            is_first_audio_frame = false;
                            if let Err(e) = ws.send(msg).await {
                                tracing::warn!("ws send error: {e}");
                                pending.push_back(chunk);
                                break CloseReason::Disconnected;
                            }
                            total_samples_sent = total_samples_sent.saturating_add(samples_in_chunk);
                        }
                        frame = ws.next() => {
                            match frame {
                                Some(Ok(Message::Text(t))) => handle_text_frame(&t, &config, stream_kind, session_start, &events_tx).await,
                                Some(Ok(Message::Close(_))) => break CloseReason::Disconnected,
                                Some(Err(e)) => { tracing::warn!("ws read error: {e}"); break CloseReason::Disconnected; }
                                None => break CloseReason::Disconnected,
                                _ => {}
                            }
                        }
                    }
                };
                if matches!(close_reason, CloseReason::Shutdown) {
                    break;
                }
            }
            Err(e) => {
                tracing::warn!("azure stt connect failed: {e}");
            }
        }

        // Backoff before reconnect.
        tokio::select! {
            _ = &mut shutdown_rx => break,
            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
        }

        // Drain any queued audio while we're disconnected; cap at max_pending.
        while let Ok(chunk) = audio_rx.try_recv() {
            pending.push_back(chunk);
        }
        let mut total: usize = pending.iter().map(|c| c.len()).sum();
        while total > max_pending_samples {
            if let Some(oldest) = pending.pop_front() {
                total = total.saturating_sub(oldest.len());
            } else {
                break;
            }
        }
    }
    tracing::info!("azure stt session ended ({:?})", stream_kind);
}

enum CloseReason {
    Shutdown,
    Disconnected,
}

async fn open_connection(
    region: &str,
    token: &str,
    config: &StreamConfig,
    request_id: &str,
    audio_session_id: &str,
    audio_offset_ms: u64,
) -> Result<WsStream, SttError> {
    // Diarization is driven by the `speech.context` message below, NOT a query
    // parameter. Older Azure regions treated `diarizationEnabled=true` as a
    // shortcut, but on the current universal/v2 service it can silently disable
    // the Conversation-mode diarizer — so we omit it and let the context message
    // be authoritative.
    let endpoint = format!(
        "wss://{region}.stt.speech.microsoft.com/speech/universal/v2?language={lang}&format=detailed",
        region = region,
        lang = config.language,
    );

    // Build the request from the URL first so tungstenite populates the WebSocket
    // handshake headers (Upgrade, Connection, Sec-WebSocket-Key, Sec-WebSocket-Version,
    // Host). Then add the Azure-specific auth + correlation headers on top.
    let connection_id = Uuid::new_v4().simple().to_string();
    let mut request = endpoint
        .as_str()
        .into_client_request()
        .map_err(|e| SttError::Internal(e.to_string()))?;
    let auth = HeaderValue::from_str(&format!("Bearer {token}"))
        .map_err(|e| SttError::Internal(e.to_string()))?;
    let conn_id = HeaderValue::from_str(&connection_id)
        .map_err(|e| SttError::Internal(e.to_string()))?;
    request.headers_mut().insert("Authorization", auth);
    request.headers_mut().insert("X-ConnectionId", conn_id);

    let (ws, _resp) = connect_async(request)
        .await
        .map_err(|e| SttError::WebSocket(e.to_string()))?;

    let mut ws = ws;
    // Send speech.config as the first message. Body context is minimal by design —
    // recognition mode, language, and format are carried in the URL query params.
    let cfg_json = serde_json::json!({
        "context": {
            "system": {
                "name": "MeetingTranscribe",
                "version": env!("CARGO_PKG_VERSION"),
                "build": "rust",
            },
            "os": {
                "platform": "Windows",
                "name": "Windows",
                "version": "",
            }
        }
    });
    let cfg_msg = format!(
        "Path:speech.config\r\nX-RequestId:{req}\r\nX-Timestamp:{ts}\r\nContent-Type:application/json\r\n\r\n{body}",
        req = request_id,
        ts = chrono::Utc::now().to_rfc3339(),
        body = cfg_json,
    );
    ws.send(Message::Text(cfg_msg))
        .await
        .map_err(|e| SttError::WebSocket(e.to_string()))?;

    // Send speech.context. On the diarization stream this is what actually turns
    // on speaker ID labeling — without it, Azure returns no SpeakerId field at
    // all. See microsoft/cognitive-services-speech-sdk-js
    // (ConversationTranscriptionServiceRecognizer.setSpeakerDiarizationJson).
    // Conversation mode on both streams keeps the recognizer alive through the
    // long silences typical in a meeting (Interactive mode — the service default
    // — ends the turn after ~5s of silence, which caused the mic to stop
    // transcribing after a pause). Diarization config only applies on the ref
    // stream.
    let mut phrase_detection = serde_json::json!({ "mode": "Conversation" });
    if config.diarization {
        phrase_detection["speakerDiarization"] = serde_json::json!({
            "mode": "Anonymous",
            "audioSessionId": audio_session_id,
            "audioOffsetMs": audio_offset_ms,
            "diarizeIntermediates": true,
        });
    }
    let ctx_body = serde_json::json!({
        "phraseDetection": phrase_detection,
        "phraseOutput": {
            "format": "Detailed",
            "detailed": { "options": [] }
        }
    });
    let ctx_msg = format!(
        "Path:speech.context\r\nX-RequestId:{req}\r\nX-Timestamp:{ts}\r\nContent-Type:application/json\r\n\r\n{body}",
        req = request_id,
        ts = chrono::Utc::now().to_rfc3339(),
        body = ctx_body,
    );
    ws.send(Message::Text(ctx_msg))
        .await
        .map_err(|e| SttError::WebSocket(e.to_string()))?;

    Ok(ws)
}

type WsStream = tokio_tungstenite::WebSocketStream<
    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
>;

fn build_audio_message(
    samples: &[i16],
    sample_rate: u32,
    request_id: &str,
    is_first_frame: bool,
) -> Message {
    // Azure USP binary audio frame wire format:
    //
    //   | 2 bytes BE: header length (H) | H bytes ASCII header | payload |
    //
    // The first frame's payload must include a RIFF/WAVE header so the service
    // can detect PCM parameters; subsequent frames carry raw little-endian PCM.
    let header = format!(
        "Path:audio\r\nX-RequestId:{req}\r\nX-Timestamp:{ts}\r\nContent-Type:audio/x-wav; codec=audio/pcm; samplerate={sr}\r\n\r\n",
        req = request_id,
        ts = chrono::Utc::now().to_rfc3339(),
        sr = sample_rate
    );
    let header_bytes = header.as_bytes();
    let header_len = header_bytes.len() as u16;

    let pcm_bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();

    let payload: Vec<u8> = if is_first_frame {
        let mut wav = wav_riff_header(sample_rate, 1, 16, pcm_bytes.len() as u32);
        wav.extend_from_slice(&pcm_bytes);
        wav
    } else {
        pcm_bytes
    };

    let mut buf = Vec::with_capacity(2 + header_bytes.len() + payload.len());
    buf.extend_from_slice(&header_len.to_be_bytes());
    buf.extend_from_slice(header_bytes);
    buf.extend_from_slice(&payload);
    Message::Binary(buf)
}

/// Build a 44-byte RIFF/WAVE header for 16-bit PCM. `data_len` is the number of
/// bytes of PCM that will follow *in the current frame*. Subsequent frames are raw
/// PCM — Azure only inspects the header on the first audio frame.
fn wav_riff_header(sample_rate: u32, channels: u16, bits_per_sample: u16, data_len: u32) -> Vec<u8> {
    let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32) / 8;
    let block_align = channels * bits_per_sample / 8;
    let mut buf = Vec::with_capacity(44);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36u32 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    buf
}

async fn handle_text_frame(
    frame: &str,
    config: &StreamConfig,
    stream_kind: StreamKind,
    session_start: Instant,
    events_tx: &mpsc::Sender<TranscriptEvent>,
) {
    // Azure text frames are "Path:<path>\r\n...\r\n\r\n<json>".
    let Some(body_start) = frame.find("\r\n\r\n") else {
        return;
    };
    let headers = &frame[..body_start];
    let body = &frame[body_start + 4..];

    let path = headers
        .lines()
        .find_map(|l| l.strip_prefix("Path:"))
        .unwrap_or("")
        .trim();

    match path {
        "speech.hypothesis" => {
            if let Ok(msg) = serde_json::from_str::<AzureHypothesis>(body) {
                let speaker = resolve_speaker(&msg.speaker_id, config);
                tracing::debug!(
                    "azure hypothesis ({:?}) speaker_raw={:?} resolved={:?}",
                    stream_kind,
                    msg.speaker_id,
                    speaker
                );
                let event = TranscriptEvent {
                    session_offset_ms: session_start.elapsed().as_millis() as u64,
                    speaker,
                    text: msg.text,
                    is_final: false,
                    confidence: None,
                    source_stream: stream_kind,
                };
                let _ = events_tx.send(event).await;
            }
        }
        "speech.phrase" => {
            if let Ok(msg) = serde_json::from_str::<AzurePhrase>(body) {
                if msg.recognition_status.as_deref() != Some("Success") {
                    tracing::info!(
                        "azure phrase ({:?}) non-success status: {:?}",
                        stream_kind,
                        msg.recognition_status
                    );
                    return;
                }
                let text = msg
                    .display_text
                    .clone()
                    .or_else(|| msg.nbest.as_ref().and_then(|n| n.first().map(|b| b.display.clone().unwrap_or_default())))
                    .unwrap_or_default();
                let confidence = msg
                    .nbest
                    .as_ref()
                    .and_then(|n| n.first().and_then(|b| b.confidence));
                let speaker = resolve_speaker(&msg.speaker_id, config);
                tracing::debug!(
                    "azure phrase ({:?}) speaker_raw={:?} resolved={:?} text_len={}",
                    stream_kind,
                    msg.speaker_id,
                    speaker,
                    text.len()
                );
                let event = TranscriptEvent {
                    session_offset_ms: session_start.elapsed().as_millis() as u64,
                    speaker,
                    text,
                    is_final: true,
                    confidence,
                    source_stream: stream_kind,
                };
                let _ = events_tx.send(event).await;
            }
        }
        other => {
            tracing::trace!("azure ({:?}) frame: {}", stream_kind, other);
        }
    }
}

fn resolve_speaker(raw: &Option<String>, config: &StreamConfig) -> SpeakerId {
    if !config.diarization {
        // Mic stream: always "You".
        return SpeakerId::You;
    }
    match raw.as_deref() {
        Some(s) if !s.is_empty() => {
            SpeakerId::parse_guest(s).unwrap_or(SpeakerId::Unknown)
        }
        _ => SpeakerId::Unknown,
    }
}

// --- Azure JSON schemas (partial — only the fields we care about) --------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AzureHypothesis {
    text: String,
    #[serde(default, rename = "SpeakerId")]
    speaker_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AzurePhrase {
    #[serde(default, rename = "RecognitionStatus")]
    recognition_status: Option<String>,
    #[serde(default, rename = "DisplayText")]
    display_text: Option<String>,
    #[serde(default, rename = "SpeakerId")]
    speaker_id: Option<String>,
    #[serde(default, rename = "NBest")]
    nbest: Option<Vec<AzureNBest>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AzureNBest {
    #[serde(default, rename = "Display")]
    display: Option<String>,
    #[serde(default, rename = "Confidence")]
    confidence: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaker_id_parses_guest_forms() {
        assert_eq!(SpeakerId::parse_guest("Guest-1"), Some(SpeakerId::Guest(1)));
        assert_eq!(SpeakerId::parse_guest("Guest_2"), Some(SpeakerId::Guest(2)));
        assert_eq!(SpeakerId::parse_guest("3"), Some(SpeakerId::Guest(3)));
        assert_eq!(SpeakerId::parse_guest("random"), None);
    }

    #[test]
    fn hypothesis_deserializes() {
        let j = r#"{"Text":"hello world","SpeakerId":"Guest-1"}"#;
        let h: AzureHypothesis = serde_json::from_str(j).unwrap();
        assert_eq!(h.text, "hello world");
        assert_eq!(h.speaker_id.as_deref(), Some("Guest-1"));
    }
}

//! DTOs shared with the frontend.
//!
//! These types are what Tauri commands return. Keep them small and JSON-shaped.
//! `ts-rs` would export them to TypeScript but we hand-mirror in
//! `src/lib/types.ts` to avoid a build-time codegen step.

use serde::{Deserialize, Serialize};

use crate::storage::{SessionSummary, TranscriptLine};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStateDto {
    pub state: String,
    pub session_id: Option<String>,
    pub started_at: Option<i64>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummaryDto {
    pub id: String,
    pub title: Option<String>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub duration_ms: Option<i64>,
    pub line_count: u32,
}

impl From<SessionSummary> for SessionSummaryDto {
    fn from(s: SessionSummary) -> Self {
        Self {
            id: s.id,
            title: s.title,
            started_at: s.started_at,
            ended_at: s.ended_at,
            duration_ms: s.duration_ms,
            line_count: s.line_count,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptLineDto {
    pub id: String,
    pub session_id: String,
    pub offset_ms: i64,
    pub stream: String,
    pub speaker: String,
    pub text: String,
    pub confidence: Option<f32>,
}

impl From<TranscriptLine> for TranscriptLineDto {
    fn from(l: TranscriptLine) -> Self {
        Self {
            id: l.id,
            session_id: l.session_id,
            offset_ms: l.offset_ms,
            stream: l.stream,
            speaker: l.speaker,
            text: l.text,
            confidence: l.confidence,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsDto {
    pub language: String,
    pub aec_enabled: bool,
    pub headphones_mode: bool,
    pub hotkey_record_toggle: String,
    pub auto_start_on_launch: bool,
    pub export_format_default: String,
    pub snowflake_sync_enabled: bool,
    pub theme: String,
    pub dev_mode: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SettingsPatchDto {
    pub language: Option<String>,
    pub aec_enabled: Option<bool>,
    pub headphones_mode: Option<bool>,
    pub hotkey_record_toggle: Option<String>,
    pub auto_start_on_launch: Option<bool>,
    pub export_format_default: Option<String>,
    pub snowflake_sync_enabled: Option<bool>,
    pub theme: Option<String>,
    pub dev_mode: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LiveMetricsDto {
    pub erle_db: f32,
    pub frame_drops_mic: u64,
    pub frame_drops_ref: u64,
    pub qpc_drift_ms: f32,
    pub stt_mic_connected: bool,
    pub stt_ref_connected: bool,
    pub stt_mic_latency_ms: u32,
    pub stt_ref_latency_ms: u32,
    pub audio_level_mic_db: f32,
    pub audio_level_ref_db: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Txt,
    Md,
    Json,
    Srt,
    Vtt,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Txt => "txt",
            ExportFormat::Md => "md",
            ExportFormat::Json => "json",
            ExportFormat::Srt => "srt",
            ExportFormat::Vtt => "vtt",
        }
    }
}

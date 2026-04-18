use serde::{Deserialize, Serialize};

use crate::audio::StreamKind;

#[derive(Debug, Clone)]
pub struct StreamConfig {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub language: String,
    pub diarization: bool,
    pub speaker_label_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum SpeakerId {
    You,
    Guest(u32),
    Unknown,
}

impl SpeakerId {
    pub fn display_label(&self) -> String {
        match self {
            SpeakerId::You => "You".into(),
            SpeakerId::Guest(n) => format!("Guest-{n}"),
            SpeakerId::Unknown => "Unknown".into(),
        }
    }

    pub fn parse_guest(label: &str) -> Option<SpeakerId> {
        // Azure emits labels like "Guest-1", "Guest_1", "1", etc. Be permissive.
        let trimmed = label.trim();
        if let Some(rest) = trimmed
            .strip_prefix("Guest-")
            .or_else(|| trimmed.strip_prefix("Guest_"))
            .or_else(|| trimmed.strip_prefix("Guest "))
        {
            if let Ok(n) = rest.parse::<u32>() {
                return Some(SpeakerId::Guest(n));
            }
        }
        if let Ok(n) = trimmed.parse::<u32>() {
            return Some(SpeakerId::Guest(n));
        }
        None
    }
}

#[derive(Debug, Clone)]
pub struct TranscriptEvent {
    pub session_offset_ms: u64,
    pub speaker: SpeakerId,
    pub text: String,
    pub is_final: bool,
    pub confidence: Option<f32>,
    pub source_stream: StreamKind,
}

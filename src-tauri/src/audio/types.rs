use std::time::Instant;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct AudioChunk {
    pub samples: Vec<f32>,
    pub captured_at: Instant,
    pub channels: u16,
    pub sample_rate: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct AudioFormat {
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamKind {
    Mic,
    Reference,
}

impl StreamKind {
    pub fn as_str(self) -> &'static str {
        match self {
            StreamKind::Mic => "mic",
            StreamKind::Reference => "ref",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcessedFrame {
    /// Exactly 480 samples at 48kHz mono (10ms of audio).
    pub samples_48k_mono: Vec<f32>,
    pub session_offset_ms: u64,
}

use thiserror::Error;

use crate::audio::aec::AecError;
use crate::audio::capture::CaptureError;
use crate::storage::StorageError;
use crate::stt::SttError;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("audio capture failed: {0}")]
    Capture(#[from] CaptureError),

    #[error("echo cancellation failed: {0}")]
    Aec(#[from] AecError),

    #[error("STT error: {0}")]
    Stt(#[from] SttError),

    #[error("storage error: {0}")]
    Storage(#[from] StorageError),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("credentials not found; set Azure key and region in Settings")]
    MissingCredentials,

    #[error("session not found: {0}")]
    SessionNotFound(String),

    #[error("invalid state: cannot {op} while {state}")]
    InvalidState {
        op: &'static str,
        state: &'static str,
    },

    #[error("internal error: {0}")]
    Internal(#[from] anyhow::Error),
}

pub type AppResult<T> = Result<T, AppError>;

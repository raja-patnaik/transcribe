pub mod aggregator;
pub mod manager;

pub use manager::*;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum SessionError {
    #[error("no active session")]
    NoActive,
    #[error("session already running")]
    AlreadyRunning,
    #[error("invalid state transition: {0}")]
    InvalidTransition(String),
    #[error(transparent)]
    Storage(#[from] crate::storage::StorageError),
    #[error(transparent)]
    Capture(#[from] crate::audio::capture::CaptureError),
    #[error(transparent)]
    Stt(#[from] crate::stt::SttError),
    #[error("internal: {0}")]
    Internal(String),
}

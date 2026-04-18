pub mod azure;
pub mod provider;
pub mod types;

pub use provider::*;
pub use types::*;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum SttError {
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("websocket error: {0}")]
    WebSocket(String),
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("provider not configured — set credentials in Settings")]
    NotConfigured,
    #[error("network error: {0}")]
    Network(String),
    #[error("internal error: {0}")]
    Internal(String),
}

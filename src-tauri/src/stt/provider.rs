use async_trait::async_trait;
use tokio::sync::{mpsc, oneshot};

use super::types::{StreamConfig, TranscriptEvent};
use super::SttError;

pub struct SttStream {
    pub audio_tx: mpsc::Sender<Vec<i16>>,
    pub events_rx: mpsc::Receiver<TranscriptEvent>,
    pub shutdown: oneshot::Sender<()>,
}

#[async_trait]
pub trait SttProvider: Send + Sync {
    async fn start_stream(&self, config: StreamConfig) -> Result<SttStream, SttError>;
}

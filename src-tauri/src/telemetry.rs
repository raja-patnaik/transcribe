use std::fs;

use tracing_appender::rolling;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Layer};

use crate::config::logs_dir;

pub fn init() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,meeting_transcribe=debug"));

    // Build optional layers as boxed trait objects so their concrete types don't
    // leak into the subscriber's generic parameters. `Option<Box<dyn Layer<_>>>`
    // is itself a `Layer` that no-ops when `None`, so the chain stays clean.
    let file_layer = logs_dir().ok().and_then(|dir| {
        if let Err(e) = fs::create_dir_all(&dir) {
            eprintln!("could not create log dir {dir:?}: {e}");
            return None;
        }
        let appender = rolling::daily(&dir, "app.log");
        let layer = fmt::layer()
            .with_writer(appender)
            .with_ansi(false)
            .json()
            .boxed();
        Some(layer)
    });

    let stderr_layer = if cfg!(debug_assertions) {
        Some(
            fmt::layer()
                .with_writer(std::io::stderr)
                .with_ansi(true)
                .boxed(),
        )
    } else {
        None
    };

    tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(stderr_layer)
        .init();
}

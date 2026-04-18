pub mod audio;
pub mod commands;
pub mod config;
pub mod dto;
pub mod error;
pub mod secrets;
pub mod session;
pub mod storage;
pub mod stt;
pub mod telemetry;

use std::sync::Arc;

use parking_lot::RwLock;
use tauri::Manager;

use crate::session::SessionManager;
use crate::storage::Storage;
use crate::stt::azure::AzureSttProvider;
use crate::stt::SttProvider;

pub struct AppState {
    pub session: Arc<SessionManager>,
    pub storage: Arc<Storage>,
    pub settings: Arc<RwLock<config::AppSettings>>,
}

pub fn run() {
    telemetry::init();

    tracing::info!("meeting-transcribe starting");

    let settings = Arc::new(RwLock::new(
        config::AppSettings::load().unwrap_or_else(|e| {
            tracing::warn!("could not load settings, using defaults: {e}");
            config::AppSettings::default()
        }),
    ));

    let storage = Arc::new(Storage::open().expect("failed to open local storage"));

    let stt: Arc<dyn SttProvider> = match secrets::get_azure_credentials() {
        Ok((key, region)) => Arc::new(AzureSttProvider::new(key, region)),
        Err(_) => {
            tracing::warn!("azure credentials not configured yet; set them from the UI");
            Arc::new(AzureSttProvider::uninitialized())
        }
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            let session = Arc::new(SessionManager::new(stt.clone(), storage.clone(), handle));
            app.manage(AppState {
                session,
                storage: storage.clone(),
                settings: settings.clone(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::start_session,
            commands::stop_session,
            commands::pause_session,
            commands::resume_session,
            commands::get_session_state,
            commands::list_sessions,
            commands::get_transcript,
            commands::rename_speaker,
            commands::delete_session,
            commands::export_transcript,
            commands::set_azure_credentials,
            commands::has_azure_credentials,
            commands::get_settings,
            commands::update_settings,
            commands::get_metrics,
            commands::check_microphone_permission,
            commands::request_microphone_permission,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

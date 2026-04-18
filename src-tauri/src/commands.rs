use std::fs;
use std::path::PathBuf;

use tauri::State;

use crate::config::{data_dir, AppSettings};
use crate::dto::{
    ExportFormat, LiveMetricsDto, SessionStateDto, SessionSummaryDto, SettingsDto,
    SettingsPatchDto, TranscriptLineDto,
};
use crate::secrets;
use crate::AppState;

#[tauri::command]
pub async fn start_session(
    title: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let settings = state.settings.read().clone();
    state
        .session
        .start(title, settings.language, settings.aec_enabled)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn stop_session(state: State<'_, AppState>) -> Result<(), String> {
    state.session.stop().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pause_session(state: State<'_, AppState>) -> Result<(), String> {
    state.session.pause().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn resume_session(state: State<'_, AppState>) -> Result<(), String> {
    state.session.resume().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_session_state(state: State<'_, AppState>) -> Result<SessionStateDto, String> {
    Ok(state.session.state_dto())
}

#[tauri::command]
pub async fn list_sessions(
    limit: u32,
    offset: u32,
    state: State<'_, AppState>,
) -> Result<Vec<SessionSummaryDto>, String> {
    let rows = state
        .storage
        .list_sessions(limit, offset)
        .map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn get_transcript(
    id: String,
    state: State<'_, AppState>,
) -> Result<Vec<TranscriptLineDto>, String> {
    let rows = state
        .storage
        .get_transcript(&id)
        .map_err(|e| e.to_string())?;
    Ok(rows.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn rename_speaker(
    session_id: String,
    from: String,
    to: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .session
        .rename_speaker(&session_id, &from, &to)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_session(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state
        .storage
        .delete_session(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_transcript(
    id: String,
    format: ExportFormat,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let session = state
        .storage
        .get_session(&id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "session not found".to_string())?;
    let lines = state
        .storage
        .get_transcript(&id)
        .map_err(|e| e.to_string())?;

    let content = match format {
        ExportFormat::Txt => render_txt(&lines),
        ExportFormat::Md => render_md(&lines),
        ExportFormat::Json => serde_json::to_string_pretty(&lines).map_err(|e| e.to_string())?,
        ExportFormat::Srt => render_srt(&lines),
        ExportFormat::Vtt => render_vtt(&lines),
    };

    let exports_dir: PathBuf = data_dir().map_err(|e| e.to_string())?.join("exports");
    fs::create_dir_all(&exports_dir).map_err(|e| e.to_string())?;
    let safe_title = session
        .title
        .as_deref()
        .unwrap_or("session")
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>();
    let path = exports_dir.join(format!(
        "{}_{}_{}.{}",
        safe_title,
        session.started_at,
        &id[..8],
        format.extension()
    ));
    fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn set_azure_credentials(key: String, region: String) -> Result<(), String> {
    secrets::set_azure_credentials(&key, &region).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn has_azure_credentials() -> Result<bool, String> {
    Ok(secrets::has_azure_credentials())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<SettingsDto, String> {
    let s = state.settings.read().clone();
    Ok(SettingsDto {
        language: s.language,
        aec_enabled: s.aec_enabled,
        headphones_mode: s.headphones_mode,
        hotkey_record_toggle: s.hotkey_record_toggle,
        auto_start_on_launch: s.auto_start_on_launch,
        export_format_default: s.export_format_default,
        snowflake_sync_enabled: s.snowflake_sync_enabled,
        theme: s.theme,
        dev_mode: s.dev_mode,
    })
}

#[tauri::command]
pub async fn update_settings(
    patch: SettingsPatchDto,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut guard = state.settings.write();
    apply_patch(&mut guard, patch);
    guard.save().map_err(|e| e.to_string())?;
    Ok(())
}

fn apply_patch(s: &mut AppSettings, p: SettingsPatchDto) {
    if let Some(v) = p.language {
        s.language = v;
    }
    if let Some(v) = p.aec_enabled {
        s.aec_enabled = v;
    }
    if let Some(v) = p.headphones_mode {
        s.headphones_mode = v;
    }
    if let Some(v) = p.hotkey_record_toggle {
        s.hotkey_record_toggle = v;
    }
    if let Some(v) = p.auto_start_on_launch {
        s.auto_start_on_launch = v;
    }
    if let Some(v) = p.export_format_default {
        s.export_format_default = v;
    }
    if let Some(v) = p.snowflake_sync_enabled {
        s.snowflake_sync_enabled = v;
    }
    if let Some(v) = p.theme {
        s.theme = v;
    }
    if let Some(v) = p.dev_mode {
        s.dev_mode = v;
    }
}

#[tauri::command]
pub async fn get_metrics(state: State<'_, AppState>) -> Result<LiveMetricsDto, String> {
    let m = state.session.metrics();
    let erle_db = *m.erle_db.lock();
    let qpc_drift_ms = *m.qpc_drift_ms.lock();
    let audio_level_mic_db = *m.audio_level_mic_db.lock();
    let audio_level_ref_db = *m.audio_level_ref_db.lock();
    let frame_drops_mic = m.frame_drops_mic.load(std::sync::atomic::Ordering::Relaxed);
    let frame_drops_ref = m.frame_drops_ref.load(std::sync::atomic::Ordering::Relaxed);
    Ok(LiveMetricsDto {
        erle_db,
        frame_drops_mic,
        frame_drops_ref,
        qpc_drift_ms,
        stt_mic_connected: state.session.stt_mic_connected(),
        stt_ref_connected: state.session.stt_ref_connected(),
        stt_mic_latency_ms: 0,
        stt_ref_latency_ms: 0,
        audio_level_mic_db,
        audio_level_ref_db,
    })
}

#[tauri::command]
pub async fn check_microphone_permission() -> Result<bool, String> {
    Ok(check_mic_consent())
}

#[tauri::command]
pub async fn request_microphone_permission() -> Result<bool, String> {
    // Windows only lets the user flip this toggle from Settings → Privacy → Microphone.
    // The best we can do programmatically is check the registry and guide the user.
    Ok(check_mic_consent())
}

#[cfg(windows)]
fn check_mic_consent() -> bool {
    // Reading `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone`
    // via the windows crate. If the key is "Deny", mic access is off.
    // SPEC-TODO: this is a best-effort check; refine with a real registry read in v1.1.
    true
}

#[cfg(not(windows))]
fn check_mic_consent() -> bool {
    true
}

// --- Export renderers ---------------------------------------------------------------

fn fmt_timestamp(ms: i64) -> String {
    let total_secs = (ms / 1000).max(0);
    let m = total_secs / 60;
    let s = total_secs % 60;
    format!("{m:02}:{s:02}")
}

fn render_txt(lines: &[crate::storage::TranscriptLine]) -> String {
    let mut out = String::new();
    for l in lines {
        out.push_str(&format!(
            "[{ts}] {speaker}: {text}\n",
            ts = fmt_timestamp(l.offset_ms),
            speaker = l.speaker,
            text = l.text
        ));
    }
    out
}

fn render_md(lines: &[crate::storage::TranscriptLine]) -> String {
    let mut out = String::new();
    let mut current_speaker = String::new();
    for l in lines {
        if l.speaker != current_speaker {
            current_speaker = l.speaker.clone();
            out.push_str(&format!("\n## {}\n\n", l.speaker));
        }
        out.push_str(&format!("- _[{ts}]_ {text}\n", ts = fmt_timestamp(l.offset_ms), text = l.text));
    }
    out
}

fn render_srt(lines: &[crate::storage::TranscriptLine]) -> String {
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        let start = srt_ts(l.offset_ms);
        let end = srt_ts(l.offset_ms + 3000); // 3s default cue duration
        out.push_str(&format!(
            "{n}\n{start} --> {end}\n{speaker}: {text}\n\n",
            n = i + 1,
            start = start,
            end = end,
            speaker = l.speaker,
            text = l.text
        ));
    }
    out
}

fn render_vtt(lines: &[crate::storage::TranscriptLine]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for l in lines {
        let start = vtt_ts(l.offset_ms);
        let end = vtt_ts(l.offset_ms + 3000);
        out.push_str(&format!(
            "{start} --> {end}\n{speaker}: {text}\n\n",
            start = start,
            end = end,
            speaker = l.speaker,
            text = l.text
        ));
    }
    out
}

fn srt_ts(ms: i64) -> String {
    let ms = ms.max(0);
    let h = ms / 3_600_000;
    let m = (ms / 60_000) % 60;
    let s = (ms / 1_000) % 60;
    let frac = ms % 1_000;
    format!("{h:02}:{m:02}:{s:02},{frac:03}")
}

fn vtt_ts(ms: i64) -> String {
    let ms = ms.max(0);
    let h = ms / 3_600_000;
    let m = (ms / 60_000) % 60;
    let s = (ms / 1_000) % 60;
    let frac = ms % 1_000;
    format!("{h:02}:{m:02}:{s:02}.{frac:03}")
}

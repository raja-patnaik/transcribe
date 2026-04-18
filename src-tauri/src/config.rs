use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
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

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "en-US".into(),
            aec_enabled: true,
            headphones_mode: false,
            hotkey_record_toggle: "Ctrl+Shift+R".into(),
            auto_start_on_launch: false,
            export_format_default: "txt".into(),
            snowflake_sync_enabled: false,
            theme: "dark".into(),
            dev_mode: false,
        }
    }
}

impl AppSettings {
    pub fn load() -> Result<Self> {
        let path = settings_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let data = fs::read_to_string(&path).with_context(|| format!("reading {path:?}"))?;
        serde_json::from_str(&data).with_context(|| format!("parsing {path:?}"))
    }

    pub fn save(&self) -> Result<()> {
        let path = settings_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(self)?;
        fs::write(&path, data).with_context(|| format!("writing {path:?}"))?;
        Ok(())
    }
}

pub fn project_dirs() -> Result<ProjectDirs> {
    ProjectDirs::from("com", "YourOrg", "MeetingTranscribe")
        .context("could not determine project directories on this system")
}

pub fn settings_path() -> Result<PathBuf> {
    Ok(project_dirs()?.config_dir().join("settings.json"))
}

pub fn data_dir() -> Result<PathBuf> {
    Ok(project_dirs()?.data_dir().to_path_buf())
}

pub fn logs_dir() -> Result<PathBuf> {
    Ok(project_dirs()?.data_local_dir().join("logs"))
}

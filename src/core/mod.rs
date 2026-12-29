mod image_ops;
mod settings;

pub use image_ops::{
    compose_image, export_image, output_dimensions, process_image, target_dimensions,
};
pub use settings::{
    CropRect, OutputFormat, ResolutionMode, Settings, DEFAULT_RESOLUTION_PRESETS,
    MAX_RESOLUTION_PRESETS,
};

use anyhow::{Context, Result};
use std::path::PathBuf;

/// Keep configuration in the conventional per-user directory without another runtime dependency.
pub fn settings_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Preferences"));
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));

    base.map(|path| path.join("ghd_crop").join("settings.toml"))
}

pub fn load_settings() -> Settings {
    let Some(path) = settings_path() else {
        return Settings::default();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str::<Settings>(&text).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn save_settings(settings: &Settings) -> Result<()> {
    let Some(path) = settings_path() else {
        anyhow::bail!("Could not locate a user configuration directory");
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).context("Could not create settings directory")?;
    }
    let contents = toml::to_string_pretty(settings).context("Could not encode settings")?;
    std::fs::write(path, contents).context("Could not save settings")
}

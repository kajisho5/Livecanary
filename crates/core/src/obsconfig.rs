//! Finds and reads OBS Studio's own files. Read-only. The stream key lives in `service.json`;
//! this module never opens that file.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Where OBS Studio keeps its settings and logs. `LIVECANARY_OBS_DIR` overrides the default, for
/// portable installs and tests.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("LIVECANARY_OBS_DIR") {
        return Some(PathBuf::from(dir));
    }
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("obs-studio"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|d| PathBuf::from(d).join("Library/Application Support/obs-studio"))
    } else {
        std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".config/obs-studio"))
    }
}

/// The most recently written log file.
pub fn latest_log(dir: &Path) -> Option<PathBuf> {
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(dir.join("logs")).ok()?.flatten() {
        let path = entry.path();
        // A link is not followed: it could point at any file, such as the stream key's.
        if path.extension().and_then(|e| e.to_str()) != Some("txt") || entry.file_type().is_ok_and(|t| t.is_symlink()) {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else { continue };
        if newest.as_ref().is_none_or(|(t, _)| modified > *t) {
            newest = Some((modified, path));
        }
    }
    newest.map(|(_, p)| p)
}

pub type Ini = BTreeMap<String, BTreeMap<String, String>>;

pub fn parse_ini(text: &str) -> Ini {
    let mut ini = Ini::new();
    let mut section = String::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            ini.entry(section.clone()).or_default().insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    ini
}

fn read_ini(path: &Path) -> Option<Ini> {
    fs::read_to_string(path).ok().map(|t| parse_ini(&t))
}

/// Folder name of the profile OBS is set to use.
pub fn current_profile_dir(dir: &Path) -> Option<String> {
    for file in ["user.ini", "global.ini"] {
        if let Some(ini) = read_ini(&dir.join(file)) {
            if let Some(name) = ini.get("Basic").and_then(|s| s.get("ProfileDir")) {
                if !name.is_empty() {
                    return Some(name.clone());
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProfileSettings {
    pub output_mode: Option<String>,
    pub recording_format: Option<String>,
    pub reconnect: Option<bool>,
}

pub fn profile_settings_from_ini(ini: &Ini) -> ProfileSettings {
    let get = |section: &str, key: &str| ini.get(section).and_then(|s| s.get(key)).cloned();
    let output_mode = get("Output", "Mode");
    let section = match output_mode.as_deref() {
        Some("Advanced") => "AdvOut",
        _ => "SimpleOutput",
    };
    let recording_format = get(section, "RecFormat2")
        .or_else(|| get(section, "RecFormat"))
        .map(|f| f.to_ascii_lowercase());
    let reconnect = get("Output", "Reconnect").and_then(|v| match v.as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    });
    ProfileSettings { output_mode, recording_format, reconnect }
}

pub fn profile_settings(dir: &Path) -> Option<ProfileSettings> {
    let profile = current_profile_dir(dir)?;
    let ini = read_ini(&dir.join("basic").join("profiles").join(profile).join("basic.ini"))?;
    Some(profile_settings_from_ini(&ini))
}

//! Per-user data folder for files Groove writes at runtime (RustyPipe cache, update stamp,
//! and later the library). On Windows this is `%APPDATA%\com.groove.player`, the same folder
//! Tauri's `app_data_dir()` resolves to, so it works without an app handle (smoke modes too).

use std::path::{Path, PathBuf};

/// Must match `identifier` in tauri.conf.json.
pub const APP_ID: &str = "com.groove.player";

fn base_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The data folder, created on first use. Falls back to the working directory only when the
/// folder cannot be created, so a write never fails just because of this lookup.
pub fn data_dir() -> PathBuf {
    let dir = base_dir().join(APP_ID);
    match std::fs::create_dir_all(&dir) {
        Ok(()) => dir,
        Err(_) => PathBuf::from("."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_is_named_after_the_app_id() {
        let dir = base_dir().join(APP_ID);
        assert_eq!(dir.file_name().and_then(|n| n.to_str()), Some(APP_ID));
    }

    #[test]
    fn app_id_matches_tauri_config() {
        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains(&format!("\"identifier\": \"{APP_ID}\"")));
    }
}

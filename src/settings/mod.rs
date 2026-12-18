use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub mod switches;

const FILE_NAME: &str = "settings.toml";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub skin: String,
    pub animations: bool,
    pub tab_status: bool,
}

pub fn describe_save_failure(launcher_dir: &Path, error: &io::Error) -> String {
    format!(
        "claude-launcher: could not save settings to {}: {error}",
        launcher_dir.join(FILE_NAME).display()
    )
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            skin: "synthwave".to_string(),
            animations: true,
            tab_status: true,
        }
    }
}

impl Settings {
    pub fn load(launcher_dir: &Path, claude_dir: &Path) -> Settings {
        Settings::load_with_warning(launcher_dir, claude_dir).0
    }

    pub fn load_with_warning(launcher_dir: &Path, claude_dir: &Path) -> (Settings, Option<String>) {
        let mut settings: Settings = fs::read_to_string(launcher_dir.join(FILE_NAME))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        let warning = settings.migrate_legacy_flag(launcher_dir, claude_dir);
        (settings, warning)
    }

    fn migrate_legacy_flag(&mut self, launcher_dir: &Path, claude_dir: &Path) -> Option<String> {
        let legacy = claude_dir.join("launcher-animations-off");
        if !legacy.exists() {
            return None;
        }
        self.animations = false;
        if let Err(error) = self.save(launcher_dir) {
            return Some(describe_save_failure(launcher_dir, &error));
        }
        let _ = fs::remove_file(&legacy);
        None
    }

    pub fn save(&self, launcher_dir: &Path) -> io::Result<()> {
        fs::create_dir_all(launcher_dir)?;
        let text = toml::to_string(self).map_err(io::Error::other)?;
        fs::write(launcher_dir.join(FILE_NAME), text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_and_roundtrip() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let loaded = Settings::load(launcher.path(), claude.path());
        assert_eq!(loaded.skin, "synthwave");
        assert!(loaded.animations);
        let changed = Settings {
            skin: "retro".to_string(),
            animations: false,
            tab_status: false,
        };
        changed.save(launcher.path()).unwrap();
        assert_eq!(Settings::load(launcher.path(), claude.path()), changed);
    }

    #[test]
    fn migrates_legacy_animation_flag() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let legacy = claude.path().join("launcher-animations-off");
        std::fs::write(&legacy, "").unwrap();
        let loaded = Settings::load(launcher.path(), claude.path());
        assert!(!loaded.animations);
        assert!(!legacy.exists());
        assert!(launcher.path().join("settings.toml").is_file());
        assert!(!Settings::load(launcher.path(), claude.path()).animations);
    }

    #[test]
    fn failed_migration_save_is_reported_and_keeps_the_legacy_flag() {
        let root = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let blocked = root.path().join("file");
        std::fs::write(&blocked, "").unwrap();
        let legacy = claude.path().join("launcher-animations-off");
        std::fs::write(&legacy, "").unwrap();
        let (settings, warning) = Settings::load_with_warning(&blocked, claude.path());
        assert!(!settings.animations);
        assert!(legacy.exists());
        let warning = warning.unwrap();
        assert!(warning.starts_with("claude-launcher: could not save settings to "));
    }

    #[test]
    fn broken_settings_file_gives_defaults() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        std::fs::write(launcher.path().join("settings.toml"), "skin = [").unwrap();
        assert_eq!(
            Settings::load(launcher.path(), claude.path()),
            Settings::default()
        );
    }
}

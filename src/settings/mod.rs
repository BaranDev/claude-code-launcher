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

fn read_settings_file(launcher_dir: &Path) -> (Settings, Option<String>) {
    let path = launcher_dir.join(FILE_NAME);
    let Ok(text) = fs::read_to_string(&path) else {
        return (Settings::default(), None);
    };
    if let Ok(settings) = toml::from_str(&text) {
        return (settings, None);
    }
    let backup = launcher_dir.join(format!("{FILE_NAME}.bak"));
    let _ = fs::write(&backup, &text);
    let warning = format!(
        "claude-launcher: could not read {}, using defaults (copy kept at {})",
        path.display(),
        backup.display()
    );
    (Settings::default(), Some(warning))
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
        let (mut settings, broken_warning) = read_settings_file(launcher_dir);
        let warning = settings.migrate_legacy_flag(launcher_dir, claude_dir);
        (settings, broken_warning.or(warning))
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
    fn broken_settings_file_gives_defaults_and_keeps_a_backup() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        std::fs::write(launcher.path().join("settings.toml"), "skin = [").unwrap();
        let (settings, warning) = Settings::load_with_warning(launcher.path(), claude.path());
        assert_eq!(settings, Settings::default());
        assert!(warning.unwrap().contains("settings.toml.bak"));
        let backup = std::fs::read_to_string(launcher.path().join("settings.toml.bak"));
        assert_eq!(backup.unwrap(), "skin = [");
    }

    #[test]
    fn a_missing_settings_file_gives_defaults_without_a_warning() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let (settings, warning) = Settings::load_with_warning(launcher.path(), claude.path());
        assert_eq!(settings, Settings::default());
        assert!(warning.is_none());
        assert!(!launcher.path().join("settings.toml.bak").exists());
    }
}

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "settings.toml";
const LEGACY_FLAG: &str = "launcher-animations-off";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub skin: String,
    pub animations: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            skin: "synthwave".to_string(),
            animations: true,
        }
    }
}

impl Settings {
    pub fn load(launcher_dir: &Path, claude_dir: &Path) -> Settings {
        let mut settings: Settings = fs::read_to_string(launcher_dir.join(FILE_NAME))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        let legacy = claude_dir.join(LEGACY_FLAG);
        if legacy.exists() {
            settings.animations = false;
            if settings.save(launcher_dir).is_ok() {
                let _ = fs::remove_file(&legacy);
            }
        }
        settings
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

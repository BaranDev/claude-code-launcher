use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "settings.toml";

pub const PAGE_SIZES: [usize; 7] = [50, 75, 100, 125, 150, 175, 200];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", try_from = "StoredTabStatus")]
pub enum TabStatus {
    Launcher,
    Everywhere,
    Off,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StoredTabStatus {
    Flag(bool),
    Name(String),
}

impl TryFrom<StoredTabStatus> for TabStatus {
    type Error = String;

    fn try_from(stored: StoredTabStatus) -> Result<TabStatus, String> {
        match stored {
            StoredTabStatus::Flag(true) => Ok(TabStatus::Launcher),
            StoredTabStatus::Flag(false) => Ok(TabStatus::Off),
            StoredTabStatus::Name(name) => match name.as_str() {
                "launcher" => Ok(TabStatus::Launcher),
                "everywhere" => Ok(TabStatus::Everywhere),
                "off" => Ok(TabStatus::Off),
                other => Err(format!("unknown tab status {other}")),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub skin: String,
    pub animations: bool,
    pub chat_skin: bool,
    pub usage_limits: bool,
    pub new_view: bool,
    pub chat_alerts: bool,
    pub companion: bool,
    pub tab_status: TabStatus,
    pub ccl_wanted: bool,
    pub added_title_env: bool,
    pub welcome_done: bool,
    pub update_check: bool,
    pub skip_version: String,
    pub last_run_version: String,
    pub page_size: usize,
    pub boot_count: u8,
    pub star_prompt_done: bool,
    pub keep_prompt_done: bool,
    pub manager_intro_done: bool,
    pub terminal_tip_done: bool,
    pub account_settled: bool,
}

pub fn describe_save_failure(launcher_dir: &Path, error: &io::Error) -> String {
    format!(
        "claude-launcher: could not save settings to {}: {error}",
        launcher_dir.join(FILE_NAME).display()
    )
}

fn read_settings_file(launcher_dir: &Path) -> (Settings, Option<String>) {
    let path = launcher_dir.join(FILE_NAME);
    let Ok(bytes) = fs::read(&path) else {
        return (Settings::default(), None);
    };
    let parsed = String::from_utf8(bytes)
        .ok()
        .and_then(|text| toml::from_str(&text).ok());
    if let Some(settings) = parsed {
        return (settings, None);
    }
    let backup = launcher_dir.join(format!("{FILE_NAME}.bak"));
    let kept = match fs::copy(&path, &backup) {
        Ok(_) => format!("copy kept at {}", backup.display()),
        Err(error) => format!("could not keep a copy at {}: {error}", backup.display()),
    };
    let warning = format!(
        "claude-launcher: could not read {}, using defaults ({kept})",
        path.display()
    );
    (Settings::default(), Some(warning))
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            skin: "synthwave".to_string(),
            animations: true,
            chat_skin: true,
            usage_limits: true,
            new_view: true,
            chat_alerts: true,
            companion: true,
            tab_status: TabStatus::Launcher,
            ccl_wanted: true,
            added_title_env: false,
            welcome_done: false,
            update_check: true,
            skip_version: String::new(),
            last_run_version: String::new(),
            page_size: PAGE_SIZES[0],
            boot_count: 0,
            star_prompt_done: false,
            keep_prompt_done: false,
            manager_intro_done: false,
            terminal_tip_done: false,
            account_settled: false,
        }
    }
}

impl Settings {
    pub fn load(launcher_dir: &Path, claude_dir: &Path) -> Settings {
        Settings::load_with_warning(launcher_dir, claude_dir).0
    }

    pub fn load_with_warning(launcher_dir: &Path, claude_dir: &Path) -> (Settings, Option<String>) {
        let (mut settings, broken_warning) = read_settings_file(launcher_dir);
        settings.normalize_page_size();
        let warning = settings.migrate_legacy_flag(launcher_dir, claude_dir);
        let warnings: Vec<String> = [broken_warning, warning].into_iter().flatten().collect();
        let combined = (!warnings.is_empty()).then(|| warnings.join("; "));
        (settings, combined)
    }

    fn normalize_page_size(&mut self) {
        if !PAGE_SIZES.contains(&self.page_size) {
            self.page_size = PAGE_SIZES[0];
        }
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
        save_toml(launcher_dir, FILE_NAME, self)
    }
}

pub fn save_toml(folder: &Path, file_name: &str, value: &impl Serialize) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let text = toml::to_string(value).map_err(io::Error::other)?;
    let temporary = folder.join(format!("{file_name}.tmp"));
    fs::write(&temporary, text)?;
    let renamed = fs::rename(&temporary, folder.join(file_name));
    if renamed.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    renamed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_from_1_1_5_keep_every_choice_and_get_the_new_defaults() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let text = "skin = \"voyage\"\nanimations = false\nchat_skin = false\ntab_status = \"off\"\nccl_wanted = false\nadded_title_env = false\nwelcome_done = true\nupdate_check = false\nskip_version = \"1.1.4\"\nlast_run_version = \"1.1.5\"\npage_size = 50\nboot_count = 3\nstar_prompt_done = true\n";
        fs::write(launcher.path().join(FILE_NAME), text).unwrap();
        let expected = Settings {
            skin: "voyage".to_string(),
            animations: false,
            chat_skin: false,
            tab_status: TabStatus::Off,
            ccl_wanted: false,
            welcome_done: true,
            update_check: false,
            skip_version: "1.1.4".to_string(),
            last_run_version: "1.1.5".to_string(),
            page_size: 50,
            boot_count: 3,
            star_prompt_done: true,
            ..Settings::default()
        };
        assert_eq!(Settings::load(launcher.path(), claude.path()), expected);
        assert!(expected.new_view);
        assert!(!expected.manager_intro_done);
    }

    #[test]
    fn settings_default_and_roundtrip() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let loaded = Settings::load(launcher.path(), claude.path());
        assert_eq!(loaded.skin, "synthwave");
        assert!(loaded.animations);
        assert!(loaded.chat_skin);
        let changed = Settings {
            skin: "retro".to_string(),
            animations: false,
            chat_skin: false,
            usage_limits: false,
            new_view: false,
            chat_alerts: false,
            companion: false,
            tab_status: TabStatus::Off,
            ccl_wanted: false,
            added_title_env: false,
            welcome_done: true,
            update_check: false,
            skip_version: "1.0.9".to_string(),
            last_run_version: "1.0.5".to_string(),
            page_size: 125,
            boot_count: 3,
            star_prompt_done: true,
            keep_prompt_done: true,
            manager_intro_done: true,
            terminal_tip_done: true,
            account_settled: true,
        };
        changed.save(launcher.path()).unwrap();
        assert_eq!(Settings::load(launcher.path(), claude.path()), changed);
    }

    #[test]
    fn chat_skin_defaults_on_and_survives_a_save() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        assert!(Settings::default().chat_skin);
        let off = Settings {
            chat_skin: false,
            ..Settings::default()
        };
        off.save(launcher.path()).unwrap();
        assert!(!Settings::load(launcher.path(), claude.path()).chat_skin);
        fs::write(launcher.path().join("settings.toml"), "skin = \"retro\"\n").unwrap();
        assert!(Settings::load(launcher.path(), claude.path()).chat_skin);
    }

    #[test]
    fn old_settings_file_gets_update_defaults() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        fs::write(
            launcher.path().join("settings.toml"),
            "skin = \"retro\"\nanimations = false\n",
        )
        .unwrap();
        let loaded = Settings::load(launcher.path(), claude.path());
        assert_eq!(loaded.skin, "retro");
        assert!(loaded.update_check);
        assert!(loaded.chat_skin);
        assert!(loaded.skip_version.is_empty());
        assert!(loaded.last_run_version.is_empty());
    }

    #[test]
    fn save_replaces_the_file_through_a_temporary_one() {
        let launcher = tempfile::tempdir().unwrap();
        let first = Settings::default();
        first.save(launcher.path()).unwrap();
        assert!(!launcher.path().join("settings.toml.tmp").exists());
        let second = Settings {
            skin: "retro".to_string(),
            ..first
        };
        fs::write(launcher.path().join("settings.toml.tmp"), "stale").unwrap();
        second.save(launcher.path()).unwrap();
        assert!(!launcher.path().join("settings.toml.tmp").exists());
        let saved = fs::read_to_string(launcher.path().join("settings.toml")).unwrap();
        assert!(saved.contains("retro"), "{saved}");
    }

    #[test]
    fn failed_save_leaves_the_old_settings_untouched() {
        let launcher = tempfile::tempdir().unwrap();
        let old = Settings::default();
        old.save(launcher.path()).unwrap();
        let before = fs::read_to_string(launcher.path().join("settings.toml")).unwrap();
        fs::create_dir(launcher.path().join("settings.toml.tmp")).unwrap();
        let changed = Settings {
            skin: "retro".to_string(),
            ..old
        };
        assert!(changed.save(launcher.path()).is_err());
        let after = fs::read_to_string(launcher.path().join("settings.toml")).unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn failed_rename_removes_the_temporary_file() {
        let launcher = tempfile::tempdir().unwrap();
        fs::create_dir(launcher.path().join("settings.toml")).unwrap();
        assert!(Settings::default().save(launcher.path()).is_err());
        assert!(!launcher.path().join("settings.toml.tmp").exists());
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
    fn a_non_utf8_settings_file_is_backed_up_and_reported() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        std::fs::write(launcher.path().join("settings.toml"), [0xff, 0xfe, 0x00]).unwrap();
        let (settings, warning) = Settings::load_with_warning(launcher.path(), claude.path());
        assert_eq!(settings, Settings::default());
        assert!(warning.unwrap().contains("settings.toml.bak"));
        let backup = std::fs::read(launcher.path().join("settings.toml.bak")).unwrap();
        assert_eq!(backup, vec![0xff, 0xfe, 0x00]);
    }

    #[test]
    fn a_failed_backup_write_is_reported() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        std::fs::write(launcher.path().join("settings.toml"), "skin = [").unwrap();
        std::fs::create_dir(launcher.path().join("settings.toml.bak")).unwrap();
        let (_, warning) = Settings::load_with_warning(launcher.path(), claude.path());
        assert!(warning.unwrap().contains("could not keep a copy"));
    }

    #[test]
    fn broken_file_and_failed_migration_save_report_both_warnings() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let file = launcher.path().join("settings.toml");
        std::fs::write(&file, "skin = [").unwrap();
        std::fs::create_dir(launcher.path().join("settings.toml.tmp")).unwrap();
        std::fs::write(claude.path().join("launcher-animations-off"), "").unwrap();
        let (_, warning) = Settings::load_with_warning(launcher.path(), claude.path());
        let warning = warning.unwrap();
        assert!(warning.contains("settings.toml.bak"), "{warning}");
        assert!(warning.contains("could not save settings"), "{warning}");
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

    fn load_text(text: &str) -> Settings {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        fs::write(launcher.path().join("settings.toml"), text).unwrap();
        Settings::load(launcher.path(), claude.path())
    }

    #[test]
    fn ccl_is_wanted_unless_the_file_says_otherwise() {
        assert!(load_text("").ccl_wanted);
        assert!(!load_text("ccl_wanted = false\n").ccl_wanted);
    }

    #[test]
    fn tab_status_loads_old_flags_and_new_names() {
        assert_eq!(
            load_text("tab_status = true\n").tab_status,
            TabStatus::Launcher
        );
        assert_eq!(load_text("tab_status = false\n").tab_status, TabStatus::Off);
        assert_eq!(
            load_text("tab_status = \"everywhere\"\n").tab_status,
            TabStatus::Everywhere
        );
        assert_eq!(
            load_text("tab_status = \"launcher\"\n").tab_status,
            TabStatus::Launcher
        );
        assert_eq!(load_text("").tab_status, TabStatus::Launcher);
        assert!(!load_text("").added_title_env);
    }

    #[test]
    fn page_size_defaults_to_fifty() {
        assert_eq!(Settings::default().page_size, 50);
        assert_eq!(load_text("").page_size, 50);
    }

    #[test]
    fn page_size_outside_the_list_loads_as_fifty() {
        assert_eq!(load_text("page_size = 60\n").page_size, 50);
        assert_eq!(load_text("page_size = 75\n").page_size, 75);
    }

    #[test]
    fn star_prompt_state_survives_a_reload() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let settings = Settings {
            boot_count: 4,
            star_prompt_done: true,
            ..Settings::default()
        };
        settings.save(launcher.path()).unwrap();
        let loaded = Settings::load(launcher.path(), claude.path());
        assert_eq!(loaded.boot_count, 4);
        assert!(loaded.star_prompt_done);
    }

    #[test]
    fn saved_page_size_survives_a_reload() {
        let launcher = tempfile::tempdir().unwrap();
        let claude = tempfile::tempdir().unwrap();
        let settings = Settings {
            page_size: 125,
            ..Settings::default()
        };
        settings.save(launcher.path()).unwrap();
        assert_eq!(
            Settings::load(launcher.path(), claude.path()).page_size,
            125
        );
    }

    #[test]
    fn tab_status_is_saved_as_a_name() {
        let launcher = tempfile::tempdir().unwrap();
        let settings = Settings {
            tab_status: TabStatus::Everywhere,
            added_title_env: true,
            ..Settings::default()
        };
        settings.save(launcher.path()).unwrap();
        let text = fs::read_to_string(launcher.path().join("settings.toml")).unwrap();
        assert!(text.contains("tab_status = \"everywhere\""), "{text}");
        assert!(text.contains("added_title_env = true"), "{text}");
    }
}

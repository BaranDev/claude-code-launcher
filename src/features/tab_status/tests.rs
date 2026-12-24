use super::*;
use crate::settings::{Settings, TabStatus};
use std::fs;

fn hooks_text(launcher: &Path) -> String {
    fs::read_to_string(launcher.join("tab-hooks.json")).unwrap()
}

#[test]
fn writes_hooks_file_with_quoted_forward_slash_path_and_spaces() {
    assert_eq!(
        quote_command_path("D:\\git clones\\bin\\claude-launcher.exe", true).unwrap(),
        "\"D:/git clones/bin/claude-launcher.exe\""
    );
    let launcher = tempfile::tempdir().unwrap();
    write_hooks_file(launcher.path(), Path::new("/opt/my tools/claude-launcher")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&hooks_text(launcher.path())).unwrap();
    let command = &parsed["hooks"]["Stop"][0]["hooks"][0]["command"];
    assert_eq!(command, "\"/opt/my tools/claude-launcher\" hook");
}

#[test]
fn refuses_unsafe_paths() {
    for exe in ["/x/a\"b", "/x/a`b", "/x/a$b", "/x/a\\b"] {
        assert!(quote_command_path(exe, false).is_err(), "{exe}");
    }
    for exe in ["/x/a\"b", "/x/a`b", "/x/a$b"] {
        let launcher = tempfile::tempdir().unwrap();
        assert!(write_hooks_file(launcher.path(), Path::new(exe)).is_err());
        assert!(!launcher.path().join("tab-hooks.json").exists());
    }
    assert!(quote_command_path("/x/a\nb", false).is_err());
    assert!(quote_command_path("C:\\x\\a$b\\l.exe", true).is_err());
    assert!(quote_command_path("C:\\x\\l.exe", true).is_ok());
}

#[test]
fn removes_file_when_off() {
    let launcher = tempfile::tempdir().unwrap();
    write_hooks_file(launcher.path(), Path::new("/opt/l")).unwrap();
    assert!(launcher.path().join("tab-hooks.json").is_file());
    remove_hooks_file(launcher.path());
    assert!(!launcher.path().join("tab-hooks.json").exists());
    remove_hooks_file(launcher.path());
}

#[test]
fn hooks_file_parses_and_lists_the_events_every_claude_knows() {
    let launcher = tempfile::tempdir().unwrap();
    write_hooks_file(launcher.path(), Path::new("/opt/l")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&hooks_text(launcher.path())).unwrap();
    let hooks = parsed["hooks"].as_object().unwrap();
    let mut events: Vec<&str> = hooks.keys().map(String::as_str).collect();
    events.sort_unstable();
    assert_eq!(
        events,
        [
            "PermissionRequest",
            "PostToolUse",
            "PreToolUse",
            "SessionEnd",
            "SessionStart",
            "Stop",
            "StopFailure",
            "UserPromptSubmit"
        ]
    );
    assert_eq!(hooks["PreToolUse"][0]["matcher"], "AskUserQuestion");
    assert_eq!(hooks["PermissionRequest"][0]["matcher"], "*");
    assert_eq!(hooks["PostToolUse"][0]["matcher"], "*");
    for groups in hooks.values() {
        let entry = &groups[0]["hooks"][0];
        assert_eq!(entry["type"], "command");
        assert_eq!(entry["timeout"], 5);
    }
}

#[test]
fn interrupt_is_listed_only_for_a_claude_that_knows_it() {
    let has_interrupt = |is_current| {
        list_events(is_current)
            .iter()
            .any(|(event, _)| *event == "Interrupt")
    };
    assert!(has_interrupt(true));
    assert!(!has_interrupt(false));
}

#[test]
fn the_installed_copy_wins_for_the_hook_command() {
    let installed = PathBuf::from("/home/u/.local/bin/claude-launcher");
    let chosen = choose_hook_exe(Some(installed.clone()), Path::new("/tmp/other"));
    assert_eq!(chosen, Some(installed));
}

#[test]
fn the_running_exe_is_used_unless_it_sits_in_an_npx_cache() {
    let own = Path::new("/opt/claude-launcher");
    assert_eq!(choose_hook_exe(None, own), Some(own.to_path_buf()));
    let cached = Path::new("/home/u/.npm/_npx/ab/node_modules/x/claude-launcher");
    assert_eq!(choose_hook_exe(None, cached), None);
}

struct Rig {
    launcher: tempfile::TempDir,
    claude: tempfile::TempDir,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            launcher: tempfile::tempdir().unwrap(),
            claude: tempfile::tempdir().unwrap(),
        }
    }

    fn hooks_file(&self) -> PathBuf {
        self.launcher.path().join("tab-hooks.json")
    }

    fn settings_text(&self) -> String {
        fs::read_to_string(self.claude.path().join("settings.json")).unwrap_or_default()
    }

    fn change(&self, settings: &mut Settings, choice: TabStatus) -> Result<(), String> {
        change_tab_status(
            settings,
            choice,
            self.launcher.path(),
            self.claude.path(),
            Path::new("/opt/claude-launcher"),
        )
    }

    fn refresh(&self, settings: &mut Settings, exe: Option<&Path>) -> Option<String> {
        refresh_tab_hooks(settings, self.launcher.path(), self.claude.path(), exe)
    }
}

#[test]
fn everywhere_writes_global_hooks_and_removes_the_hooks_file() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    rig.change(&mut settings, TabStatus::Launcher).unwrap();
    assert!(rig.hooks_file().is_file());
    rig.change(&mut settings, TabStatus::Everywhere).unwrap();
    assert!(!rig.hooks_file().exists());
    assert_eq!(settings.tab_status, TabStatus::Everywhere);
    assert!(settings.added_title_env);
    assert!(rig.settings_text().contains("claude-launcher\\\" hook"));
}

#[test]
fn off_and_launcher_take_the_global_entries_back_out() {
    for target in [TabStatus::Off, TabStatus::Launcher] {
        let rig = Rig::new();
        let mut settings = Settings::default();
        rig.change(&mut settings, TabStatus::Everywhere).unwrap();
        rig.change(&mut settings, target).unwrap();
        assert_eq!(settings.tab_status, target);
        assert!(!settings.added_title_env);
        assert!(!rig.settings_text().contains("claude-launcher"));
        assert!(!rig.settings_text().contains("DISABLE_TERMINAL_TITLE"));
        assert_eq!(rig.hooks_file().is_file(), target == TabStatus::Launcher);
    }
}

#[test]
fn a_failed_change_keeps_the_old_choice() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    rig.change(&mut settings, TabStatus::Launcher).unwrap();
    fs::write(rig.claude.path().join("settings.json"), "{ nope").unwrap();
    assert!(rig.change(&mut settings, TabStatus::Everywhere).is_err());
    assert_eq!(settings.tab_status, TabStatus::Launcher);
    assert_eq!(rig.settings_text(), "{ nope");
    assert!(rig.hooks_file().is_file());
}

#[test]
fn a_failed_change_to_launcher_leaves_no_hooks_file() {
    let rig = Rig::new();
    fs::write(rig.claude.path().join("settings.json"), "{ nope").unwrap();
    let mut settings = Settings {
        tab_status: TabStatus::Off,
        ..Settings::default()
    };
    assert!(rig.change(&mut settings, TabStatus::Launcher).is_err());
    assert_eq!(settings.tab_status, TabStatus::Off);
    assert!(!rig.hooks_file().exists());
}

#[test]
fn a_failed_change_to_off_keeps_the_hooks_file() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    rig.change(&mut settings, TabStatus::Launcher).unwrap();
    fs::write(rig.claude.path().join("settings.json"), "{ nope").unwrap();
    assert!(rig.change(&mut settings, TabStatus::Off).is_err());
    assert_eq!(settings.tab_status, TabStatus::Launcher);
    assert!(rig.hooks_file().is_file());
}

#[test]
fn refresh_in_every_mode_matches_the_choice() {
    let rig = Rig::new();
    let exe = Path::new("/opt/claude-launcher");
    let mut settings = Settings::default();
    assert_eq!(rig.refresh(&mut settings, Some(exe)), None);
    assert!(rig.hooks_file().is_file());
    settings.tab_status = TabStatus::Everywhere;
    assert_eq!(rig.refresh(&mut settings, Some(exe)), None);
    assert!(!rig.hooks_file().exists());
    assert!(rig.settings_text().contains("SessionEnd"));
    let saved = Settings::load(rig.launcher.path(), rig.claude.path());
    assert!(saved.added_title_env);
    settings.tab_status = TabStatus::Off;
    assert_eq!(rig.refresh(&mut settings, Some(exe)), None);
    assert!(!rig.hooks_file().exists());
    assert!(!rig.settings_text().contains("claude-launcher"));
}

#[test]
fn refresh_rewrites_global_entries_when_the_command_changed() {
    let rig = Rig::new();
    let mut settings = Settings {
        tab_status: TabStatus::Everywhere,
        ..Settings::default()
    };
    rig.refresh(&mut settings, Some(Path::new("/old/claude-launcher")));
    rig.refresh(&mut settings, Some(Path::new("/new/claude-launcher")));
    assert!(!rig.settings_text().contains("/old/"));
    assert!(rig.settings_text().contains("/new/claude-launcher"));
}

#[test]
fn everywhere_without_an_exe_warns_and_changes_nothing() {
    let rig = Rig::new();
    fs::write(rig.hooks_file(), "{}").unwrap();
    let mut settings = Settings {
        tab_status: TabStatus::Everywhere,
        ..Settings::default()
    };
    let warning = rig.refresh(&mut settings, None).unwrap();
    assert!(warning.contains("ccl"), "{warning}");
    assert!(rig.hooks_file().exists());
    assert_eq!(rig.settings_text(), "");
}

#[test]
fn refresh_reports_an_unreadable_settings_file() {
    let rig = Rig::new();
    fs::write(rig.claude.path().join("settings.json"), "{ nope").unwrap();
    let mut settings = Settings {
        tab_status: TabStatus::Everywhere,
        ..Settings::default()
    };
    let warning = rig
        .refresh(&mut settings, Some(Path::new("/opt/claude-launcher")))
        .unwrap();
    assert!(warning.contains("settings.json"), "{warning}");
    assert_eq!(rig.settings_text(), "{ nope");
}

const USER_ONLY: &str = "{\n  \"hooks\": {\n    \"Stop\": [{ \"hooks\": [{ \"type\": \"command\", \"command\": \"my-script\" }] }]\n  }\n}\n";

fn assert_left_alone(content: &str, tab_status: TabStatus) {
    let rig = Rig::new();
    let path = rig.claude.path().join("settings.json");
    fs::write(&path, content).unwrap();
    let mut settings = Settings {
        tab_status,
        ..Settings::default()
    };
    let exe = Path::new("/opt/claude-launcher");
    assert_eq!(rig.refresh(&mut settings, Some(exe)), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), content);
    assert!(
        !rig.claude
            .path()
            .join("settings.json.launcher-backup")
            .exists()
    );
}

#[test]
fn launcher_and_off_leave_a_settings_file_without_our_entries_alone() {
    for mode in [TabStatus::Launcher, TabStatus::Off] {
        assert_left_alone(USER_ONLY, mode);
        assert_left_alone("{ not json", mode);
    }
}

#[test]
fn launcher_removes_leftover_entries_and_backs_up_once() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    rig.change(&mut settings, TabStatus::Everywhere).unwrap();
    let before = rig.settings_text();
    settings.tab_status = TabStatus::Launcher;
    assert_eq!(
        rig.refresh(&mut settings, Some(Path::new("/opt/claude-launcher"))),
        None
    );
    assert!(!rig.settings_text().contains("claude-launcher"));
    let backup = rig.claude.path().join("settings.json.launcher-backup");
    assert_eq!(fs::read_to_string(backup).unwrap(), before);
}

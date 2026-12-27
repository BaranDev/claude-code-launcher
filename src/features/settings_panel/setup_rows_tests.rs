use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use tempfile::TempDir;

use super::setup_rows::{Direction, RowValue, SetupChoices, SetupModel, SetupRow, list_setup_rows};
use crate::settings::{Settings, TabStatus};
use crate::setup::ccl::find_install_dir;
use crate::setup::env::{SetupEnv, drop_npx_folders};
use crate::setup::profile::{find_fragment_path, is_profile_on};

struct Rig {
    root: TempDir,
    added: Rc<RefCell<Vec<PathBuf>>>,
    current_exe: PathBuf,
}

impl Rig {
    fn new() -> Rig {
        let root = tempfile::tempdir().unwrap();
        let build = root.path().join("build");
        fs::create_dir_all(&build).unwrap();
        let current_exe = build.join("claude-launcher.exe");
        fs::write(&current_exe, "binary").unwrap();
        Rig {
            root,
            added: Rc::new(RefCell::new(Vec::new())),
            current_exe,
        }
    }

    fn home(&self) -> PathBuf {
        self.root.path().join("home")
    }

    fn local_app_data(&self) -> PathBuf {
        self.root.path().join("local")
    }

    fn launcher_dir(&self) -> PathBuf {
        self.home().join(".claude").join("launcher")
    }

    fn install_dir(&self) -> PathBuf {
        find_install_dir(true, &self.home(), Some(&self.local_app_data()))
    }

    fn make_file(&self, folder: &str, name: &str) -> PathBuf {
        let dir = self.root.path().join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), "x").unwrap();
        dir
    }

    fn env(&self, search: &[PathBuf]) -> SetupEnv {
        let added = Rc::clone(&self.added);
        SetupEnv {
            is_windows: true,
            home: self.home(),
            local_app_data: Some(self.local_app_data()),
            search_path: std::env::join_paths(search).unwrap(),
            launcher_dir: self.launcher_dir(),
            claude_dir: self.home().join(".claude"),
            current_exe: Some(self.current_exe.clone()),
            add_to_path: Box::new(move |dir| {
                added.borrow_mut().push(dir.to_path_buf());
                Ok(())
            }),
        }
    }

    fn open(&self, search: &[PathBuf], is_first_run: bool) -> SetupModel {
        SetupModel::open(self.env(search), &Settings::default(), is_first_run)
    }

    fn open_with_shell(&self, is_first_run: bool) -> SetupModel {
        let shell = self.make_file("shell", "pwsh.exe");
        self.open(&[shell], is_first_run)
    }
}

fn exe_in(dir: &Path) -> PathBuf {
    dir.join("claude-launcher.exe")
}

#[test]
fn the_terminal_profile_row_exists_only_on_windows() {
    assert_eq!(
        list_setup_rows(true),
        [
            SetupRow::Ccl,
            SetupRow::Profile,
            SetupRow::TabStatus,
            SetupRow::Animations,
            SetupRow::Skin
        ]
    );
    assert_eq!(
        list_setup_rows(false),
        [
            SetupRow::Ccl,
            SetupRow::TabStatus,
            SetupRow::Animations,
            SetupRow::Skin
        ]
    );
}

#[test]
fn first_run_turns_ccl_and_profile_on_and_keeps_the_saved_tab_status() {
    let rig = Rig::new();
    let model = rig.open_with_shell(true);
    assert_eq!(
        model.wanted,
        SetupChoices {
            ccl_on: true,
            profile_on: true,
            tab_status: TabStatus::Launcher
        }
    );
    assert!(!model.actual.ccl_on);
    assert!(!model.actual.profile_on);
}

#[test]
fn later_openings_show_the_current_state() {
    let rig = Rig::new();
    rig.make_file("home/x", "unused");
    let install = rig.install_dir();
    fs::create_dir_all(&install).unwrap();
    fs::write(install.join("ccl.exe"), "x").unwrap();
    let model = rig.open(&[], false);
    assert!(model.wanted.ccl_on);
    assert!(!model.wanted.profile_on);
    assert_eq!(model.wanted, model.actual);
    let off = Rig::new().open(&[], false);
    assert!(!off.wanted.ccl_on);
}

#[test]
fn a_locked_ccl_stays_off_and_names_its_path() {
    let rig = Rig::new();
    let other = rig.make_file("npm", "ccl.exe");
    let mut model = rig.open(std::slice::from_ref(&other), true);
    assert!(!model.wanted.ccl_on);
    let summary = model.describe_row(SetupRow::Ccl);
    assert_eq!(summary.value, RowValue::Locked);
    let shown = summary.hint;
    let found = other.join("ccl.exe").display().to_string();
    let expected = crate::text::keep_path_end(&found, 56);
    assert!(shown.contains(&expected), "{shown}");
    assert!(!model.change_row(SetupRow::Ccl, Direction::Forward));
    assert!(!model.wanted.ccl_on);
}

#[test]
fn a_locked_ccl_with_a_non_npx_running_exe_still_defaults_the_profile_on() {
    let rig = Rig::new();
    let other = rig.make_file("npm", "ccl.exe");
    let model = rig.open(&[other], true);
    assert!(model.wanted.profile_on);
}

#[test]
fn a_locked_ccl_with_an_npx_running_exe_leaves_the_profile_off() {
    let mut rig = Rig::new();
    let cached = rig.root.path().join("_npx").join("x");
    fs::create_dir_all(&cached).unwrap();
    rig.current_exe = exe_in(&cached);
    let other = rig.make_file("npm", "ccl.exe");
    let model = rig.open(&[other], true);
    assert!(!model.wanted.profile_on);
}

#[test]
fn turning_the_profile_on_turns_ccl_on_and_turning_ccl_off_turns_the_profile_off() {
    let rig = Rig::new();
    let mut model = rig.open(&[], false);
    assert!(model.change_row(SetupRow::Profile, Direction::Forward));
    assert!(model.wanted.profile_on);
    assert!(model.wanted.ccl_on);
    assert!(model.change_row(SetupRow::Ccl, Direction::Forward));
    assert!(!model.wanted.ccl_on);
    assert!(!model.wanted.profile_on);
}

#[test]
fn tab_status_cycles_forward_and_backward() {
    let rig = Rig::new();
    let mut model = rig.open(&[], false);
    let mut seen = Vec::new();
    for _ in 0..3 {
        model.change_row(SetupRow::TabStatus, Direction::Forward);
        seen.push(model.wanted.tab_status);
    }
    assert_eq!(
        seen,
        [TabStatus::Everywhere, TabStatus::Off, TabStatus::Launcher]
    );
    model.change_row(SetupRow::TabStatus, Direction::Backward);
    assert_eq!(model.wanted.tab_status, TabStatus::Off);
    model.change_row(SetupRow::TabStatus, Direction::Backward);
    assert_eq!(model.wanted.tab_status, TabStatus::Everywhere);
}

#[test]
fn animations_and_skin_are_not_model_rows() {
    let rig = Rig::new();
    let mut model = rig.open(&[], false);
    assert!(!model.change_row(SetupRow::Animations, Direction::Forward));
    assert!(!model.change_row(SetupRow::Skin, Direction::Forward));
}

#[test]
fn applying_ccl_on_installs_both_copies_and_adds_the_folder_to_the_path() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], false);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    let install = rig.install_dir();
    assert!(exe_in(&install).is_file());
    assert!(install.join("ccl.exe").is_file());
    assert_eq!(*rig.added.borrow(), vec![install]);
    assert!(model.actual.ccl_on);
}

#[test]
fn applying_ccl_off_removes_only_the_alias() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], false);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    let mut model = rig.open(&[], false);
    assert!(model.wanted.ccl_on);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    assert!(exe_in(&rig.install_dir()).is_file());
    assert!(!rig.install_dir().join("ccl.exe").exists());
    assert!(!model.actual.ccl_on);
}

#[test]
fn applying_the_profile_writes_the_fragment_for_the_installed_copy() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut model = rig.open_with_shell(true);
    assert!(model.apply_changes(&mut settings));
    assert!(is_profile_on(&rig.local_app_data()));
    let text = fs::read_to_string(find_fragment_path(&rig.local_app_data())).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    let command = parsed["profiles"][0]["commandline"].as_str().unwrap();
    assert!(
        command.contains(&exe_in(&rig.install_dir()).display().to_string()),
        "{command}"
    );
    assert!(command.contains("pwsh.exe"), "{command}");
    let hints = model.describe_row(SetupRow::Profile).hint;
    assert!(
        hints.contains("restart Windows Terminal to see it"),
        "{hints}"
    );
    assert!(rig.launcher_dir().join("assets").join("icon.png").is_file());
}

#[test]
fn a_first_start_with_npx_installs_ccl_and_the_profile() {
    let rig = Rig::new();
    let shell = rig.make_file("shell", "pwsh.exe");
    let cached = "npm-cache/_npx/1a2b3c/node_modules/.bin";
    let bin = rig.make_file(cached, "claude-launcher.cmd");
    fs::write(bin.join("ccl.cmd"), "node @barandev\\claude-launcher").unwrap();
    let exe = rig.make_file("npm-cache/_npx/1a2b3c/package", "claude-launcher.exe");
    let search = std::env::join_paths([&bin, &shell]).unwrap();
    let env = SetupEnv {
        search_path: drop_npx_folders(&search),
        current_exe: Some(exe_in(&exe)),
        ..rig.env(&[])
    };
    let mut model = SetupModel::open(env, &Settings::default(), true);
    assert!(model.apply_changes(&mut Settings::default()));
    assert!(rig.install_dir().join("ccl.exe").is_file());
    assert!(exe_in(&rig.install_dir()).is_file());
    assert!(is_profile_on(&rig.local_app_data()));
}

#[test]
fn turning_the_profile_off_removes_the_fragment() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut model = rig.open_with_shell(true);
    assert!(model.apply_changes(&mut settings));
    model.change_row(SetupRow::Profile, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    assert!(!is_profile_on(&rig.local_app_data()));
}

#[test]
fn a_locked_ccl_profile_launches_the_running_exe_by_its_full_path() {
    let rig = Rig::new();
    let other = rig.make_file("npm", "ccl.exe");
    let shell = rig.make_file("shell", "pwsh.exe");
    let mut settings = Settings::default();
    let mut model = rig.open(&[other, shell], true);
    assert!(model.apply_changes(&mut settings));
    let text = fs::read_to_string(find_fragment_path(&rig.local_app_data())).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    let command = parsed["profiles"][0]["commandline"].as_str().unwrap();
    let expected = format!("& '{}'", rig.current_exe.display());
    assert!(command.contains(&expected), "{command}");
    assert!(!exe_in(&rig.install_dir()).exists());
}

#[test]
fn a_locked_ccl_with_an_npx_running_exe_fails_the_profile_row() {
    let mut rig = Rig::new();
    let cached = rig.root.path().join("_npx").join("x");
    fs::create_dir_all(&cached).unwrap();
    rig.current_exe = exe_in(&cached);
    let other = rig.make_file("npm", "ccl.exe");
    let shell = rig.make_file("shell", "pwsh.exe");
    let mut settings = Settings::default();
    let mut model = rig.open(&[other, shell], false);
    model.change_row(SetupRow::Profile, Direction::Forward);
    assert!(!model.apply_changes(&mut settings));
    let failure = model.describe_row(SetupRow::Profile).failure.unwrap();
    assert!(failure.contains("ccl command"), "{failure}");
    assert!(!is_profile_on(&rig.local_app_data()));
}

#[test]
fn a_missing_powershell_fails_the_profile_row_and_revert_restores_the_row() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], false);
    model.change_row(SetupRow::Profile, Direction::Forward);
    assert!(!model.apply_changes(&mut settings));
    let failure = model.describe_row(SetupRow::Profile).failure.unwrap();
    assert!(failure.contains("PowerShell"), "{failure}");
    assert!(model.actual.ccl_on);
    model.revert_failed_rows();
    assert!(!model.wanted.profile_on);
    assert!(model.wanted.ccl_on);
}

#[test]
fn a_failed_ccl_install_shows_its_reason_and_holds_back_the_profile() {
    let rig = Rig::new();
    fs::create_dir_all(rig.local_app_data().join("Programs")).unwrap();
    fs::write(rig.install_dir(), "a file where the folder should be").unwrap();
    let shell = rig.make_file("shell", "pwsh.exe");
    let mut settings = Settings::default();
    let mut model = rig.open(&[shell], true);
    assert!(!model.apply_changes(&mut settings));
    assert!(model.describe_row(SetupRow::Ccl).failure.is_some());
    assert!(model.describe_row(SetupRow::Profile).failure.is_some());
    assert!(!is_profile_on(&rig.local_app_data()));
    model.revert_failed_rows();
    assert_eq!(model.wanted, model.actual);
}

#[test]
fn tab_status_changes_apply_and_save_at_once() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], false);
    model.change_row(SetupRow::TabStatus, Direction::Backward);
    assert!(model.apply_changes(&mut settings));
    assert_eq!(settings.tab_status, TabStatus::Off);
    let claude = rig.home().join(".claude");
    let saved = Settings::load(&rig.launcher_dir(), &claude);
    assert_eq!(saved.tab_status, TabStatus::Off);
    assert_eq!(model.actual.tab_status, TabStatus::Off);
}

#[test]
fn every_claude_chat_from_an_npx_copy_turns_ccl_on_first() {
    let mut rig = Rig::new();
    let cached = rig.root.path().join("_npx").join("x");
    fs::create_dir_all(&cached).unwrap();
    rig.current_exe = exe_in(&cached);
    fs::write(&rig.current_exe, "binary").unwrap();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], false);
    model.change_row(SetupRow::TabStatus, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    assert!(exe_in(&rig.install_dir()).is_file());
    assert!(model.actual.ccl_on);
    assert!(model.wanted.ccl_on);
    assert_eq!(settings.tab_status, TabStatus::Everywhere);
    let text = fs::read_to_string(rig.home().join(".claude").join("settings.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    let command = parsed["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(command.ends_with("claude-launcher.exe\" hook"), "{command}");
    assert!(
        command.contains("claude-launcher/claude-launcher.exe"),
        "{command}"
    );
}

#[test]
fn a_failed_tab_status_change_keeps_the_old_value_and_shows_the_reason() {
    let rig = Rig::new();
    fs::create_dir_all(rig.home().join(".claude")).unwrap();
    fs::write(
        rig.home().join(".claude").join("settings.json"),
        "{ not json",
    )
    .unwrap();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], false);
    model.change_row(SetupRow::TabStatus, Direction::Forward);
    assert!(!model.apply_changes(&mut settings));
    assert!(model.describe_row(SetupRow::TabStatus).failure.is_some());
    model.revert_failed_rows();
    assert_eq!(model.wanted.tab_status, TabStatus::Launcher);
    assert_eq!(settings.tab_status, TabStatus::Launcher);
}

#[test]
fn the_unix_hint_asks_for_the_path_entry_only_when_it_is_missing() {
    let rig = Rig::new();
    let bin = rig.home().join(".local").join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("ccl"), "claude-launcher ccl shim").unwrap();
    let mut missing = rig.env(&[]);
    missing.is_windows = false;
    let model = SetupModel::open(missing, &Settings::default(), false);
    let hints = model.describe_row(SetupRow::Ccl).hint;
    assert!(hints.contains("Add ~/.local/bin to your PATH"), "{hints}");
    let mut present = rig.env(std::slice::from_ref(&bin));
    present.is_windows = false;
    let model = SetupModel::open(present, &Settings::default(), false);
    let hints = model.describe_row(SetupRow::Ccl).hint;
    assert!(!hints.contains("PATH"), "{hints}");
    assert!(hints.contains("Type ccl in any terminal"), "{hints}");
}

fn install_with_every_chat(rig: &Rig, settings: &mut Settings) {
    let mut model = rig.open(&[], false);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    model.change_row(SetupRow::TabStatus, Direction::Forward);
    assert!(model.apply_changes(settings));
    assert_eq!(settings.tab_status, TabStatus::Everywhere);
}

fn read_hook_command(rig: &Rig) -> Option<String> {
    let text = fs::read_to_string(rig.home().join(".claude").join("settings.json")).ok()?;
    let parsed: serde_json::Value = serde_json::from_str(&text).ok()?;
    parsed["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .map(str::to_string)
}

#[test]
fn turning_ccl_off_points_every_chat_hooks_at_the_running_exe() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    install_with_every_chat(&rig, &mut settings);
    fs::remove_file(exe_in(&rig.install_dir())).unwrap();
    let before = read_hook_command(&rig).unwrap();
    assert!(before.contains("Programs/claude-launcher/"), "{before}");
    let mut model = SetupModel::open(rig.env(&[]), &settings, false);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    let after = read_hook_command(&rig).unwrap();
    assert!(after.contains("build/claude-launcher.exe"), "{after}");
    assert_eq!(settings.tab_status, TabStatus::Everywhere);
    assert_eq!(model.actual.tab_status, TabStatus::Everywhere);
}

#[test]
fn turning_ccl_off_from_an_npx_copy_falls_back_to_launcher_chats_with_a_reason() {
    let mut rig = Rig::new();
    let cached = rig.root.path().join("_npx").join("x");
    fs::create_dir_all(&cached).unwrap();
    rig.current_exe = exe_in(&cached);
    fs::write(&rig.current_exe, "binary").unwrap();
    let mut settings = Settings::default();
    install_with_every_chat(&rig, &mut settings);
    fs::remove_file(exe_in(&rig.install_dir())).unwrap();
    let mut model = SetupModel::open(rig.env(&[]), &settings, false);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    assert_eq!(settings.tab_status, TabStatus::Launcher);
    assert_eq!(model.wanted.tab_status, TabStatus::Launcher);
    assert!(rig.launcher_dir().join("tab-hooks.json").is_file());
    assert_eq!(read_hook_command(&rig), None);
    let hints = model.describe_row(SetupRow::TabStatus).hint;
    assert!(hints.contains("because the ccl command is off"), "{hints}");
    let saved = Settings::load(&rig.launcher_dir(), &rig.home().join(".claude"));
    assert_eq!(saved.tab_status, TabStatus::Launcher);
}

#[test]
fn a_failed_repoint_of_the_hooks_counts_as_a_failed_pass() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    install_with_every_chat(&rig, &mut settings);
    fs::write(
        rig.home().join(".claude").join("settings.json"),
        "{ not json",
    )
    .unwrap();
    let mut model = SetupModel::open(rig.env(&[]), &settings, false);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(!model.apply_changes(&mut settings));
    assert!(model.describe_row(SetupRow::TabStatus).failure.is_some());
}

#[test]
fn the_npx_fallback_honors_a_tab_status_of_off_chosen_in_the_same_pass() {
    let mut rig = Rig::new();
    let cached = rig.root.path().join("_npx").join("x");
    fs::create_dir_all(&cached).unwrap();
    rig.current_exe = exe_in(&cached);
    fs::write(&rig.current_exe, "binary").unwrap();
    let mut settings = Settings::default();
    install_with_every_chat(&rig, &mut settings);
    fs::remove_file(exe_in(&rig.install_dir())).unwrap();
    let mut model = SetupModel::open(rig.env(&[]), &settings, false);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    model.change_row(SetupRow::TabStatus, Direction::Backward);
    model.change_row(SetupRow::TabStatus, Direction::Backward);
    assert!(model.apply_changes(&mut settings));
    assert_eq!(settings.tab_status, TabStatus::Off);
    assert_eq!(model.actual.tab_status, TabStatus::Off);
    assert!(!rig.launcher_dir().join("tab-hooks.json").exists());
    let hints = model.describe_row(SetupRow::TabStatus).hint;
    assert!(!hints.contains("because"), "{hints}");
}

#[test]
fn an_old_failure_is_cleared_by_the_next_pass() {
    let rig = Rig::new();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], false);
    model.change_row(SetupRow::Profile, Direction::Forward);
    assert!(!model.apply_changes(&mut settings));
    model.revert_failed_rows();
    assert!(model.describe_row(SetupRow::Profile).failure.is_some());
    model.change_row(SetupRow::TabStatus, Direction::Backward);
    assert!(model.apply_changes(&mut settings));
    assert!(model.describe_row(SetupRow::Profile).failure.is_none());
}

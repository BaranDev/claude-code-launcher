use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::setup_rows::{Direction, SetupModel, SetupRow};
use crate::settings::{Settings, TabStatus};
use crate::setup::ccl::find_install_dir;
use crate::setup::env::SetupEnv;

struct Rig {
    root: TempDir,
}

impl Rig {
    fn new() -> Rig {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("build")).unwrap();
        fs::write(
            root.path().join("build").join("claude-launcher.exe"),
            "binary",
        )
        .unwrap();
        Rig { root }
    }

    fn home(&self) -> PathBuf {
        self.root.path().join("home")
    }

    fn launcher_dir(&self) -> PathBuf {
        self.home().join(".claude").join("launcher")
    }

    fn install_dir(&self) -> PathBuf {
        find_install_dir(true, &self.home(), Some(&self.root.path().join("local")))
    }

    fn npm_dir(&self) -> PathBuf {
        let dir = self.root.path().join("npm");
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_npm_install(&self) -> PathBuf {
        let dir = self.npm_dir();
        let text = "node_modules\\@barandev\\claude-launcher\\bin\\x.js";
        for name in ["claude-launcher.cmd", "ccl.cmd", "ccl.ps1", "ccl"] {
            fs::write(dir.join(name), text).unwrap();
        }
        dir
    }

    fn env(&self, search: &[&Path]) -> SetupEnv {
        SetupEnv {
            is_windows: true,
            home: self.home(),
            local_app_data: Some(self.root.path().join("local")),
            search_path: std::env::join_paths(search).unwrap(),
            launcher_dir: self.launcher_dir(),
            claude_dir: self.home().join(".claude"),
            current_exe: Some(self.root.path().join("build").join("claude-launcher.exe")),
            add_to_path: Box::new(|_| Ok(())),
        }
    }

    fn open(&self, search: &[&Path], settings: &Settings) -> SetupModel {
        SetupModel::open(self.env(search), settings, false)
    }
}

#[test]
fn an_npx_row_is_labeled_with_both_commands() {
    let rig = Rig::new();
    let model = rig.open(&[], &Settings::default());
    assert_eq!(
        model.find_row_label(SetupRow::Ccl),
        "Open by typing ccl or claude-launcher"
    );
}

#[test]
fn an_installed_row_keeps_the_short_label() {
    let rig = Rig::new();
    let npm = rig.make_npm_install();
    let model = rig.open(&[&npm], &Settings::default());
    assert_eq!(model.find_row_label(SetupRow::Ccl), "Open by typing ccl");
}

#[test]
fn an_npm_ccl_is_ours_and_toggleable() {
    let rig = Rig::new();
    let npm = rig.make_npm_install();
    let model = rig.open(&[&npm], &Settings::default());
    assert!(model.actual.ccl_on);
    assert!(model.wanted.ccl_on);
    let hints = model.describe_row(SetupRow::Ccl).hint;
    assert!(!hints.contains("Another ccl"), "{hints}");
}

#[test]
fn npm_off_then_on_removes_and_rewrites_the_shims_and_remembers_the_choice() {
    let rig = Rig::new();
    let npm = rig.make_npm_install();
    let mut settings = Settings::default();
    let mut model = rig.open(&[&npm], &settings);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    assert!(!npm.join("ccl.cmd").exists());
    assert!(npm.join("claude-launcher.cmd").is_file());
    assert!(!settings.ccl_wanted);
    let saved = Settings::load(&rig.launcher_dir(), &rig.home().join(".claude"));
    assert!(!saved.ccl_wanted);
    let mut model = rig.open(&[&npm], &settings);
    assert!(!model.wanted.ccl_on);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    assert!(npm.join("ccl.cmd").is_file());
    assert!(npm.join("ccl.ps1").is_file());
    assert!(settings.ccl_wanted);
    assert!(!rig.install_dir().join("ccl.exe").exists());
}

#[test]
fn one_liner_off_keeps_claude_launcher_and_on_recreates_the_alias() {
    let rig = Rig::new();
    let install = rig.install_dir();
    fs::create_dir_all(&install).unwrap();
    fs::write(install.join("claude-launcher.exe"), "binary").unwrap();
    fs::write(install.join("ccl.exe"), "binary").unwrap();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], &settings);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    assert!(install.join("claude-launcher.exe").is_file());
    assert!(!install.join("ccl.exe").exists());
    let mut model = rig.open(&[], &settings);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    assert!(install.join("ccl.exe").is_file());
    assert!(settings.ccl_wanted);
}

#[test]
fn turning_ccl_off_does_not_block_tab_status_everywhere() {
    let rig = Rig::new();
    let install = rig.install_dir();
    fs::create_dir_all(&install).unwrap();
    fs::write(install.join("claude-launcher.exe"), "binary").unwrap();
    fs::write(install.join("ccl.exe"), "binary").unwrap();
    fs::create_dir_all(rig.home().join(".claude")).unwrap();
    let mut settings = Settings::default();
    let mut model = rig.open(&[], &settings);
    model.change_row(SetupRow::Ccl, Direction::Forward);
    assert!(model.apply_changes(&mut settings));
    let mut model = rig.open(&[], &settings);
    model.change_row(SetupRow::TabStatus, Direction::Forward);
    assert_eq!(model.wanted.tab_status, TabStatus::Everywhere);
    assert!(model.apply_changes(&mut settings));
    assert_eq!(settings.tab_status, TabStatus::Everywhere);
    assert!(!install.join("ccl.exe").exists());
}

#[test]
fn a_foreign_ccl_still_locks_the_row() {
    let rig = Rig::new();
    let other = rig.npm_dir();
    fs::write(other.join("ccl.cmd"), "@echo clozure").unwrap();
    let mut model = rig.open(&[&other], &Settings::default());
    assert!(!model.change_row(SetupRow::Ccl, Direction::Forward));
}

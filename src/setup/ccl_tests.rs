use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::tempdir;

use super::ccl::*;

fn search_path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

fn fake_exe(dir: &Path) -> PathBuf {
    let exe = dir.join("source.bin");
    fs::write(&exe, b"binary").unwrap();
    exe
}

#[test]
fn windows_install_dir_is_under_local_app_data_programs() {
    assert_eq!(
        find_install_dir(true, Path::new("H"), Some(Path::new("L"))),
        Path::new("L").join("Programs").join("claude-launcher")
    );
}

#[test]
fn windows_install_dir_falls_back_to_home() {
    assert_eq!(
        find_install_dir(true, Path::new("H"), None),
        Path::new("H")
            .join("AppData")
            .join("Local")
            .join("Programs")
            .join("claude-launcher")
    );
}

#[test]
fn unix_install_dir_is_local_bin() {
    assert_eq!(
        find_install_dir(false, Path::new("H"), Some(Path::new("L"))),
        Path::new("H").join(".local").join("bin")
    );
}

#[cfg(windows)]
const CCL_NAME: &str = "ccl.exe";
#[cfg(unix)]
const CCL_NAME: &str = "ccl";

#[cfg(windows)]
fn put_own_ccl(install: &Path) {
    fs::write(install.join(CCL_NAME), b"x").unwrap();
}

#[cfg(unix)]
fn put_own_ccl(install: &Path) {
    std::os::unix::fs::symlink("claude-launcher", install.join(CCL_NAME)).unwrap();
}

#[test]
fn state_is_on_when_ccl_is_in_the_install_dir() {
    let install = tempdir().unwrap();
    put_own_ccl(install.path());
    let state = read_ccl_state(
        install.path(),
        &search_path_of(&[install.path()]),
        cfg!(windows),
    );
    assert_eq!(state, CclState::On);
}

#[test]
fn state_is_locked_when_another_ccl_is_on_the_path() {
    let install = tempdir().unwrap();
    let other = tempdir().unwrap();
    fs::write(other.path().join(CCL_NAME), b"x").unwrap();
    let state = read_ccl_state(
        install.path(),
        &search_path_of(&[install.path(), other.path()]),
        cfg!(windows),
    );
    assert_eq!(state, CclState::Locked(other.path().join(CCL_NAME)));
}

#[test]
fn state_is_off_when_no_ccl_exists() {
    let install = tempdir().unwrap();
    let other = tempdir().unwrap();
    let state = read_ccl_state(
        install.path(),
        &search_path_of(&[other.path()]),
        cfg!(windows),
    );
    assert_eq!(state, CclState::Off);
}

#[test]
fn windows_style_install_copies_both_exes_and_records_the_path_step() {
    let work = tempdir().unwrap();
    let install = work.path().join("inst");
    let exe = fake_exe(work.path());
    let recorded = RefCell::new(Vec::new());
    let record = |dir: &Path| {
        recorded.borrow_mut().push(dir.to_path_buf());
        Ok(())
    };
    install_ccl(&install, &exe, true, &record).unwrap();
    install_ccl(&install, &exe, true, &record).unwrap();
    assert_eq!(
        fs::read(install.join("claude-launcher.exe")).unwrap(),
        b"binary"
    );
    assert_eq!(fs::read(install.join("ccl.exe")).unwrap(), b"binary");
    assert_eq!(*recorded.borrow(), vec![install.clone(), install.clone()]);
    assert_eq!(
        find_installed_exe(&install, true),
        Some(install.join("claude-launcher.exe"))
    );
    remove_ccl_alias(&install, true).unwrap();
    assert!(!install.join("ccl.exe").exists());
    assert_eq!(
        find_installed_exe(&install, true),
        Some(install.join("claude-launcher.exe"))
    );
}

#[test]
fn path_step_failure_is_reported() {
    let work = tempdir().unwrap();
    let exe = fake_exe(work.path());
    let failing = |_: &Path| Err("no registry".to_string());
    let result = install_ccl(&work.path().join("inst"), &exe, true, &failing);
    assert_eq!(result, Err("no registry".to_string()));
}

#[cfg(unix)]
#[test]
fn unix_install_makes_a_copy_and_a_symlink_and_removes_them() {
    let work = tempdir().unwrap();
    let install = work.path().join("bin");
    let exe = fake_exe(work.path());
    let untouched = |_: &Path| Err("must not run".to_string());
    install_ccl(&install, &exe, false, &untouched).unwrap();
    install_ccl(&install, &exe, false, &untouched).unwrap();
    assert_eq!(
        fs::read(install.join("claude-launcher")).unwrap(),
        b"binary"
    );
    assert_eq!(
        fs::read_link(install.join("ccl")).unwrap(),
        Path::new("claude-launcher")
    );
    assert_eq!(
        find_installed_exe(&install, false),
        Some(install.join("claude-launcher"))
    );
    remove_ccl_alias(&install, false).unwrap();
    remove_ccl_alias(&install, false).unwrap();
    assert!(install.join("claude-launcher").exists());
    assert!(fs::symlink_metadata(install.join("ccl")).is_err());
}

#[cfg(unix)]
#[test]
fn unix_install_from_the_installed_exe_only_links() {
    let work = tempdir().unwrap();
    let install = work.path().join("bin");
    fs::create_dir_all(&install).unwrap();
    let exe = install.join("claude-launcher");
    fs::write(&exe, b"binary").unwrap();
    install_ccl(&install, &exe, false, &|_| Ok(())).unwrap();
    assert_eq!(fs::read(&exe).unwrap(), b"binary");
    assert_eq!(
        fs::read_link(install.join("ccl")).unwrap(),
        Path::new("claude-launcher")
    );
}

#[test]
fn failed_copy_restores_the_original_target() {
    let work = tempdir().unwrap();
    let install = work.path().join("inst");
    let exe = fake_exe(work.path());
    install_ccl(&install, &exe, true, &|_| Ok(())).unwrap();
    fs::write(install.join("claude-launcher.exe"), b"old contents").unwrap();
    let missing = work.path().join("missing.bin");
    assert!(install_ccl(&install, &missing, true, &|_| Ok(())).is_err());
    assert_eq!(
        fs::read(install.join("claude-launcher.exe")).unwrap(),
        b"old contents"
    );
    assert!(!install.join("claude-launcher.exe.old").exists());
}

#[test]
fn ccl_cmd_in_the_install_dir_is_not_ours() {
    let install = tempdir().unwrap();
    fs::write(install.path().join("ccl.cmd"), b"x").unwrap();
    let state = read_ccl_state(install.path(), &search_path_of(&[install.path()]), true);
    assert_eq!(state, CclState::Locked(install.path().join("ccl.cmd")));
}

#[test]
fn removing_the_alias_keeps_claude_launcher_exe() {
    let install = tempdir().unwrap();
    fs::write(install.path().join("claude-launcher.exe"), b"b").unwrap();
    fs::write(install.path().join("ccl.exe"), b"b").unwrap();
    remove_ccl_alias(install.path(), true).unwrap();
    assert!(install.path().join("claude-launcher.exe").is_file());
    assert!(!install.path().join("ccl.exe").exists());
}

#[test]
fn a_foreign_unix_ccl_in_the_install_dir_is_locked_not_on() {
    let install = tempdir().unwrap();
    fs::write(install.path().join("ccl"), b"clozure").unwrap();
    let state = read_ccl_state(install.path(), &search_path_of(&[install.path()]), false);
    assert_eq!(state, CclState::Locked(install.path().join("ccl")));
}

#[test]
fn unwanted_enforcement_keeps_a_foreign_unix_ccl() {
    let install = tempdir().unwrap();
    fs::write(install.path().join("ccl"), b"clozure").unwrap();
    let search = search_path_of(&[install.path()]);
    drop_unwanted_ccl(false, install.path(), &search, false).unwrap();
    remove_ccl_alias(install.path(), false).unwrap();
    assert_eq!(fs::read(install.path().join("ccl")).unwrap(), b"clozure");
}

#[test]
fn installing_never_replaces_a_foreign_unix_ccl() {
    let work = tempdir().unwrap();
    let install = work.path().join("bin");
    fs::create_dir_all(&install).unwrap();
    fs::write(install.join("ccl"), b"clozure").unwrap();
    let exe = fake_exe(work.path());
    let result = install_ccl(&install, &exe, false, &|_| Ok(()));
    assert!(result.is_err());
    assert_eq!(fs::read(install.join("ccl")).unwrap(), b"clozure");
}

fn list_folder_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn install_removes_every_aside_copy_it_can() {
    let work = tempdir().unwrap();
    let install = work.path().join("inst");
    let exe = fake_exe(work.path());
    install_ccl(&install, &exe, true, &|_| Ok(())).unwrap();
    fs::write(install.join("ccl.exe.old"), b"a").unwrap();
    fs::write(install.join("ccl.exe.0a1b2c3d.old"), b"b").unwrap();
    fs::write(install.join("ccl.exe.keep"), b"c").unwrap();
    install_ccl(&install, &exe, true, &|_| Ok(())).unwrap();
    assert_eq!(
        list_folder_names(&install),
        ["ccl.exe", "ccl.exe.keep", "claude-launcher.exe"]
    );
}

#[cfg(windows)]
#[test]
fn a_busy_old_copy_sends_the_next_swap_to_a_unique_name() {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    let work = tempdir().unwrap();
    let install = work.path().join("inst");
    let exe = fake_exe(work.path());
    install_ccl(&install, &exe, true, &|_| Ok(())).unwrap();
    let target = install.join("ccl.exe");
    fs::write(&target, b"current").unwrap();
    fs::write(install.join("ccl.exe.old"), b"running").unwrap();
    let busy = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(install.join("ccl.exe.old"))
        .unwrap();
    install_ccl(&install, &exe, true, &|_| Ok(())).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"binary");
    assert_eq!(
        list_folder_names(&install),
        ["ccl.exe", "ccl.exe.old", "claude-launcher.exe"]
    );
    drop(busy);
    install_ccl(&install, &exe, true, &|_| Ok(())).unwrap();
    assert_eq!(
        list_folder_names(&install),
        ["ccl.exe", "claude-launcher.exe"]
    );
}

#[test]
fn removing_the_alias_also_clears_its_aside_copies() {
    let install = tempdir().unwrap();
    fs::write(install.path().join("ccl.exe"), b"b").unwrap();
    fs::write(install.path().join("ccl.exe.old"), b"b").unwrap();
    fs::write(install.path().join("ccl.exe.0a1b2c3d.old"), b"b").unwrap();
    remove_ccl_alias(install.path(), true).unwrap();
    assert!(list_folder_names(install.path()).is_empty());
}

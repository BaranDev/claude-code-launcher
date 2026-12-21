use std::ffi::OsString;
use std::fs;
use std::path::Path;

use tempfile::tempdir;

use super::ccl::*;
use super::ccl_npm::*;

fn search_path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

fn write_npm_text_shims(bin: &Path) {
    fs::write(
        bin.join("ccl.cmd"),
        "\"%dp0%\\node_modules\\@barandev\\claude-launcher\\bin\\claude-launcher.js\" %*",
    )
    .unwrap();
    fs::write(
        bin.join("ccl.ps1"),
        "& \"$basedir/node_modules/@barandev/claude-launcher/bin/claude-launcher.js\" $args",
    )
    .unwrap();
    fs::write(
        bin.join("ccl"),
        "exec node \"$basedir/node_modules/@barandev/claude-launcher/bin/claude-launcher.js\" \"$@\"",
    )
    .unwrap();
    fs::write(
        bin.join("claude-launcher.cmd"),
        "@barandev\\claude-launcher",
    )
    .unwrap();
}

#[test]
fn an_npm_cmd_shim_is_ours() {
    let install = tempdir().unwrap();
    let bin = tempdir().unwrap();
    write_npm_text_shims(bin.path());
    let state = read_ccl_state(
        install.path(),
        &search_path_of(&[install.path(), bin.path()]),
        true,
    );
    assert_eq!(state, CclState::Npm(bin.path().to_path_buf()));
}

#[test]
fn an_npm_ps1_shim_alone_is_ours() {
    let install = tempdir().unwrap();
    let bin = tempdir().unwrap();
    write_npm_text_shims(bin.path());
    fs::remove_file(bin.path().join("ccl.cmd")).unwrap();
    let state = read_ccl_state(install.path(), &search_path_of(&[bin.path()]), true);
    assert_eq!(state, CclState::Npm(bin.path().to_path_buf()));
}

#[test]
fn an_extensionless_npm_shim_alone_is_ours_on_windows() {
    let install = tempdir().unwrap();
    let bin = tempdir().unwrap();
    write_npm_text_shims(bin.path());
    fs::remove_file(bin.path().join("ccl.cmd")).unwrap();
    fs::remove_file(bin.path().join("ccl.ps1")).unwrap();
    let state = read_ccl_state(install.path(), &search_path_of(&[bin.path()]), true);
    assert_eq!(state, CclState::Npm(bin.path().to_path_buf()));
}

#[test]
fn a_foreign_extensionless_ccl_on_windows_is_ignored() {
    let install = tempdir().unwrap();
    let bin = tempdir().unwrap();
    fs::write(bin.path().join("ccl"), "#!/bin/sh\necho clozure").unwrap();
    let state = read_ccl_state(install.path(), &search_path_of(&[bin.path()]), true);
    assert_eq!(state, CclState::Off);
}

#[test]
fn a_foreign_ccl_cmd_stays_locked() {
    let install = tempdir().unwrap();
    let bin = tempdir().unwrap();
    fs::write(bin.path().join("ccl.cmd"), "@echo clozure").unwrap();
    let state = read_ccl_state(install.path(), &search_path_of(&[bin.path()]), true);
    assert_eq!(state, CclState::Locked(bin.path().join("ccl.cmd")));
}

#[cfg(unix)]
#[test]
fn an_npm_symlink_is_ours_on_unix() {
    let install = tempdir().unwrap();
    let root = tempdir().unwrap();
    let package = root
        .path()
        .join("lib/node_modules/@barandev/claude-launcher/bin");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("claude-launcher.js"), "js").unwrap();
    let bin = root.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let target = package.join("claude-launcher.js");
    std::os::unix::fs::symlink(&target, bin.join("ccl")).unwrap();
    let state = read_ccl_state(install.path(), &search_path_of(&[&bin]), false);
    assert_eq!(state, CclState::Npm(bin));
}

#[cfg(unix)]
#[test]
fn a_foreign_symlink_stays_locked_on_unix() {
    let install = tempdir().unwrap();
    let root = tempdir().unwrap();
    let other = root.path().join("other.sh");
    fs::write(&other, "sh").unwrap();
    let bin = root.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    std::os::unix::fs::symlink(&other, bin.join("ccl")).unwrap();
    let state = read_ccl_state(install.path(), &search_path_of(&[&bin]), false);
    assert_eq!(state, CclState::Locked(bin.join("ccl")));
}

#[test]
fn npm_off_then_on_round_trips_the_shim_files() {
    let bin = tempdir().unwrap();
    let install = tempdir().unwrap();
    fs::write(
        bin.path().join("claude-launcher.cmd"),
        "@barandev\\claude-launcher",
    )
    .unwrap();
    write_npm_ccl(bin.path(), true).unwrap();
    let names = ["ccl.cmd", "ccl.ps1", "ccl"];
    let first: Vec<String> = names
        .iter()
        .map(|name| fs::read_to_string(bin.path().join(name)).unwrap())
        .collect();
    assert!(
        first
            .iter()
            .all(|text| text.contains("claude-launcher ccl shim"))
    );
    let state = read_ccl_state(install.path(), &search_path_of(&[bin.path()]), true);
    assert_eq!(state, CclState::Npm(bin.path().to_path_buf()));
    remove_npm_ccl(bin.path()).unwrap();
    assert!(names.iter().all(|name| !bin.path().join(name).exists()));
    assert!(bin.path().join("claude-launcher.cmd").is_file());
    write_npm_ccl(bin.path(), true).unwrap();
    let second: Vec<String> = names
        .iter()
        .map(|name| fs::read_to_string(bin.path().join(name)).unwrap())
        .collect();
    assert_eq!(first, second);
}

#[test]
fn removing_npm_shims_leaves_a_foreign_ccl_cmd() {
    let bin = tempdir().unwrap();
    fs::write(bin.path().join("ccl.cmd"), "@echo clozure").unwrap();
    remove_npm_ccl(bin.path()).unwrap();
    assert!(bin.path().join("ccl.cmd").is_file());
}

#[test]
fn the_npm_folder_is_found_from_the_launcher_shim_when_ccl_is_off() {
    let bin = tempdir().unwrap();
    let other = tempdir().unwrap();
    fs::write(
        bin.path().join("claude-launcher.cmd"),
        "@barandev\\claude-launcher",
    )
    .unwrap();
    let search = search_path_of(&[other.path(), bin.path()]);
    assert_eq!(
        find_npm_bin_dir(&CclState::Off, &search, true),
        Some(bin.path().to_path_buf())
    );
    assert_eq!(
        find_npm_bin_dir(&CclState::Off, &search_path_of(&[other.path()]), true),
        None
    );
}

#[test]
fn unwanted_ccl_is_removed_again_after_an_update_put_it_back() {
    let bin = tempdir().unwrap();
    let install = tempdir().unwrap();
    let search = search_path_of(&[install.path(), bin.path()]);
    fs::write(
        bin.path().join("claude-launcher.cmd"),
        "@barandev\\claude-launcher",
    )
    .unwrap();
    write_npm_ccl(bin.path(), true).unwrap();
    drop_unwanted_ccl(true, install.path(), &search, true).unwrap();
    assert!(bin.path().join("ccl.cmd").is_file());
    drop_unwanted_ccl(false, install.path(), &search, true).unwrap();
    assert!(!bin.path().join("ccl.cmd").exists());
    assert!(bin.path().join("claude-launcher.cmd").is_file());
}

#[test]
fn unwanted_one_liner_ccl_is_removed_but_the_launcher_stays() {
    let install = tempdir().unwrap();
    fs::write(install.path().join("ccl.exe"), "b").unwrap();
    fs::write(install.path().join("claude-launcher.exe"), "b").unwrap();
    drop_unwanted_ccl(
        false,
        install.path(),
        &search_path_of(&[install.path()]),
        true,
    )
    .unwrap();
    assert!(!install.path().join("ccl.exe").exists());
    assert!(install.path().join("claude-launcher.exe").is_file());
}

#[test]
fn unwanted_enforcement_never_touches_a_foreign_ccl() {
    let install = tempdir().unwrap();
    let bin = tempdir().unwrap();
    fs::write(bin.path().join("ccl.cmd"), "@echo clozure").unwrap();
    let search = search_path_of(&[install.path(), bin.path()]);
    drop_unwanted_ccl(false, install.path(), &search, true).unwrap();
    assert!(bin.path().join("ccl.cmd").is_file());
}

#[test]
fn only_shims_the_launcher_wrote_count_as_written() {
    let bin = tempdir().unwrap();
    write_npm_text_shims(bin.path());
    assert!(!is_written_shim(&bin.path().join("ccl.cmd")));
    write_npm_ccl(bin.path(), true).unwrap();
    assert!(is_written_shim(&bin.path().join("ccl.cmd")));
    assert!(is_written_shim(&bin.path().join("ccl.ps1")));
    assert!(is_written_shim(&bin.path().join("ccl")));
}

#[test]
fn turning_npm_on_leaves_a_foreign_extensionless_ccl() {
    let bin = tempdir().unwrap();
    fs::write(bin.path().join("ccl"), "clozure").unwrap();
    let result = write_npm_ccl(bin.path(), true);
    assert!(result.is_err());
    assert_eq!(
        fs::read_to_string(bin.path().join("ccl")).unwrap(),
        "clozure"
    );
    assert!(is_written_shim(&bin.path().join("ccl.cmd")));
}

#[test]
fn turning_npm_on_leaves_a_foreign_ccl_cmd_and_writes_the_rest() {
    let bin = tempdir().unwrap();
    fs::write(bin.path().join("ccl.cmd"), "@echo clozure").unwrap();
    assert!(write_npm_ccl(bin.path(), true).is_err());
    assert_eq!(
        fs::read_to_string(bin.path().join("ccl.cmd")).unwrap(),
        "@echo clozure"
    );
    assert!(is_written_shim(&bin.path().join("ccl.ps1")));
}

#[test]
fn turning_npm_on_leaves_a_foreign_unix_ccl() {
    let bin = tempdir().unwrap();
    fs::write(bin.path().join("ccl"), "clozure").unwrap();
    assert!(write_npm_ccl(bin.path(), false).is_err());
    assert_eq!(
        fs::read_to_string(bin.path().join("ccl")).unwrap(),
        "clozure"
    );
}

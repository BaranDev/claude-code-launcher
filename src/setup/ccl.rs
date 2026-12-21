use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::launch::find_on_path;
use crate::setup::aside::{move_aside, remove_aside_copies};
use crate::setup::ccl_npm::{is_owned_shim, is_written_shim, remove_npm_ccl};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CclState {
    On,
    Off,
    Npm(PathBuf),
    Locked(PathBuf),
}

fn list_ccl_names(is_windows: bool) -> &'static [&'static str] {
    match is_windows {
        true => &["ccl.exe", "ccl.cmd", "ccl.ps1", "ccl"],
        false => &["ccl"],
    }
}

fn name_launcher_file(is_windows: bool) -> &'static str {
    match is_windows {
        true => "claude-launcher.exe",
        false => "claude-launcher",
    }
}

fn is_present(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn is_own_alias(path: &Path, is_windows: bool) -> bool {
    is_present(path) && (is_windows || is_written_shim(path))
}

fn is_same_file(first: &Path, second: &Path) -> bool {
    match (fs::canonicalize(first), fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => false,
    }
}

pub fn find_install_dir(is_windows: bool, home: &Path, local_app_data: Option<&Path>) -> PathBuf {
    if !is_windows {
        return home.join(".local").join("bin");
    }
    let base = match local_app_data {
        Some(path) => path.to_path_buf(),
        None => home.join("AppData").join("Local"),
    };
    base.join("Programs").join("claude-launcher")
}

pub fn read_ccl_state(install_dir: &Path, search_path: &OsStr, is_windows: bool) -> CclState {
    let names = list_ccl_names(is_windows);
    if is_own_alias(&install_dir.join(names[0]), is_windows) {
        return CclState::On;
    }
    let is_candidate = |path: &Path| path.is_file() && is_plausible_ccl(path, is_windows);
    match find_on_path(search_path, names, &is_candidate) {
        Some(found) => classify_found_ccl(found),
        None => CclState::Off,
    }
}

fn is_plausible_ccl(path: &Path, is_windows: bool) -> bool {
    let is_bare = path.file_name() == Some(OsStr::new("ccl"));
    !(is_windows && is_bare) || is_owned_shim(path)
}

fn classify_found_ccl(found: PathBuf) -> CclState {
    let is_exe = found.extension() == Some(OsStr::new("exe"));
    let folder = found.parent().map(Path::to_path_buf);
    match (is_exe, is_owned_shim(&found), folder) {
        (false, true, Some(folder)) => CclState::Npm(folder),
        _ => CclState::Locked(found),
    }
}

pub fn find_installed_exe(install_dir: &Path, is_windows: bool) -> Option<PathBuf> {
    let exe = install_dir.join(name_launcher_file(is_windows));
    exe.is_file().then_some(exe)
}

pub(super) fn format_io_error(action: &str, path: &Path, error: io::Error) -> String {
    format!("could not {action} {}: {error}", path.display())
}

fn replace_with_copy(source: &Path, target: &Path) -> Result<(), String> {
    if is_same_file(source, target) {
        return Ok(());
    }
    let aside = move_present_target_aside(target)?;
    if let Err(error) = fs::copy(source, target) {
        restore_moved_aside(aside, target);
        return Err(format_io_error("copy to", target, error));
    }
    remove_aside_copies(target);
    Ok(())
}

fn move_present_target_aside(target: &Path) -> Result<Option<PathBuf>, String> {
    if !is_present(target) {
        return Ok(None);
    }
    move_aside(target)
        .map(Some)
        .map_err(|error| format_io_error("move aside", target, error))
}

fn restore_moved_aside(aside: Option<PathBuf>, target: &Path) {
    let Some(aside) = aside else {
        return;
    };
    let _ = fs::rename(aside, target);
}

fn install_windows_copies(install_dir: &Path, exe: &Path) -> Result<(), String> {
    for name in [name_launcher_file(true), "ccl.exe"] {
        replace_with_copy(exe, &install_dir.join(name))?;
    }
    Ok(())
}

#[cfg(unix)]
fn mark_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .map_err(|error| format_io_error("make executable", path, error))
}

#[cfg(not(unix))]
fn mark_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(unix)]
pub(super) fn link_ccl(link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(name_launcher_file(false), link)
        .map_err(|error| format_io_error("link", link, error))
}

#[cfg(not(unix))]
pub(super) fn link_ccl(_link: &Path) -> Result<(), String> {
    Err("symbolic links are not supported on this system".to_string())
}

fn install_unix_copy_and_link(install_dir: &Path, exe: &Path) -> Result<(), String> {
    let target = install_dir.join(name_launcher_file(false));
    if !is_same_file(exe, &target) {
        let _ = fs::remove_file(&target);
        fs::copy(exe, &target).map_err(|error| format_io_error("copy to", &target, error))?;
    }
    mark_executable(&target)?;
    let link = install_dir.join("ccl");
    if is_present(&link) && !is_written_shim(&link) {
        return Err(format!(
            "left {} alone because it is not ours",
            link.display()
        ));
    }
    if is_present(&link) {
        fs::remove_file(&link).map_err(|error| format_io_error("replace", &link, error))?;
    }
    link_ccl(&link)
}

pub fn install_ccl(
    install_dir: &Path,
    exe: &Path,
    is_windows: bool,
    add_to_path: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<(), String> {
    fs::create_dir_all(install_dir)
        .map_err(|error| format_io_error("create", install_dir, error))?;
    if !is_windows {
        return install_unix_copy_and_link(install_dir, exe);
    }
    install_windows_copies(install_dir, exe)?;
    add_to_path(install_dir)
}

pub(super) fn remove_or_park(path: &Path) -> Result<(), String> {
    remove_aside_copies(path);
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => move_aside(path)
            .map(|_| ())
            .map_err(|error| format_io_error("remove", path, error)),
    }
}

pub fn remove_ccl_alias(install_dir: &Path, is_windows: bool) -> Result<(), String> {
    let name = match is_windows {
        true => "ccl.exe",
        false => "ccl",
    };
    let path = install_dir.join(name);
    if !is_windows && is_present(&path) && !is_written_shim(&path) {
        return Ok(());
    }
    remove_or_park(&path)
}

pub fn drop_unwanted_ccl(
    is_wanted: bool,
    install_dir: &Path,
    search_path: &OsStr,
    is_windows: bool,
) -> Result<(), String> {
    if is_wanted {
        return Ok(());
    }
    match read_ccl_state(install_dir, search_path, is_windows) {
        CclState::On => remove_ccl_alias(install_dir, is_windows),
        CclState::Npm(bin_dir) => remove_npm_ccl(&bin_dir),
        CclState::Off | CclState::Locked(_) => Ok(()),
    }
}

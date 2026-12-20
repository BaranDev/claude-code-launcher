use std::fs;
use std::path::{Path, PathBuf};

use crate::launch::find_on_path;
use crate::setup::ccl::{CclState, find_installed_exe, format_io_error, link_ccl, remove_or_park};

const SHIM_MARKER: &str = "claude-launcher ccl shim";

pub fn list_shim_names() -> [&'static str; 3] {
    ["ccl.cmd", "ccl.ps1", "ccl"]
}

fn read_shim_text(path: &Path) -> String {
    let is_small = fs::metadata(path).is_ok_and(|meta| meta.len() <= 16 * 1024);
    if !is_small {
        return String::new();
    }
    fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}

fn is_npm_link(target: &Path) -> bool {
    let text = target.to_string_lossy().replace('\\', "/");
    text.contains("@barandev/claude-launcher")
}

fn is_npm_text(text: &str) -> bool {
    text.contains("@barandev\\claude-launcher") || text.contains("@barandev/claude-launcher")
}

fn is_owned_link(path: &Path, target: &Path) -> bool {
    let points_at_sibling = target == Path::new("claude-launcher");
    let sibling = path.with_file_name("claude-launcher");
    let is_sibling_npm = fs::read_link(sibling).is_ok_and(|link| is_npm_link(&link));
    is_npm_link(target) || (points_at_sibling && is_sibling_npm)
}

pub fn is_owned_shim(path: &Path) -> bool {
    match fs::read_link(path) {
        Ok(target) => is_owned_link(path, &target),
        Err(_) => {
            let text = read_shim_text(path);
            is_npm_text(&text) || text.contains(SHIM_MARKER)
        }
    }
}

pub fn is_written_shim(path: &Path) -> bool {
    match fs::read_link(path) {
        Ok(target) => target == Path::new("claude-launcher"),
        Err(_) => read_shim_text(path).contains(SHIM_MARKER),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CclHome {
    Alias,
    Npm(PathBuf),
    Full,
}

pub fn find_ccl_home(
    state: &CclState,
    install_dir: &Path,
    search_path: &std::ffi::OsStr,
    is_windows: bool,
) -> CclHome {
    let npm_dir = find_npm_bin_dir(state, search_path, is_windows);
    let has_install = find_installed_exe(install_dir, is_windows).is_some();
    match (state, npm_dir, has_install) {
        (CclState::Npm(dir), _, _) => CclHome::Npm(dir.clone()),
        (CclState::On, _, _) | (_, _, true) => CclHome::Alias,
        (_, Some(dir), false) => CclHome::Npm(dir),
        (_, None, false) => CclHome::Full,
    }
}

pub fn find_npm_bin_dir(
    state: &CclState,
    search_path: &std::ffi::OsStr,
    is_windows: bool,
) -> Option<PathBuf> {
    if let CclState::Npm(dir) = state {
        return Some(dir.clone());
    }
    let names: &[&str] = match is_windows {
        true => &["claude-launcher.cmd"],
        false => &["claude-launcher"],
    };
    let found = find_on_path(search_path, names, &|path| is_owned_shim(path))?;
    found.parent().map(Path::to_path_buf)
}

pub fn remove_npm_ccl(bin_dir: &Path) -> Result<(), String> {
    for name in list_shim_names() {
        let path = bin_dir.join(name);
        let is_removable = fs::symlink_metadata(&path).is_ok() && is_owned_shim(&path);
        if is_removable {
            remove_or_park(&path)?;
        }
    }
    Ok(())
}

fn write_shim(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|error| format_io_error("write", path, error))
}

fn is_free_or_owned(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err() || is_owned_shim(path)
}

fn write_one_ccl(path: &Path, text: &str, is_windows: bool) -> Result<(), String> {
    if is_windows {
        return write_shim(path, text);
    }
    remove_or_park(path)?;
    link_ccl(path)
}

pub fn write_npm_ccl(bin_dir: &Path, is_windows: bool) -> Result<(), String> {
    let targets: Vec<(&str, &str)> = match is_windows {
        true => vec![
            (
                "ccl.cmd",
                "@rem claude-launcher ccl shim\r\n@\"%~dp0claude-launcher.cmd\" %*\r\n",
            ),
            (
                "ccl.ps1",
                "# claude-launcher ccl shim\r\n& \"$PSScriptRoot/claude-launcher.ps1\" @args\r\nexit $LASTEXITCODE\r\n",
            ),
            (
                "ccl",
                "#!/bin/sh\n# claude-launcher ccl shim\nexec \"$(dirname \"$0\")/claude-launcher\" \"$@\"\n",
            ),
        ],
        false => vec![("ccl", "")],
    };
    let mut left_alone = Vec::new();
    for (name, text) in targets {
        let path = bin_dir.join(name);
        match is_free_or_owned(&path) {
            true => write_one_ccl(&path, text, is_windows)?,
            false => left_alone.push(path.display().to_string()),
        }
    }
    match left_alone.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "left {} alone because it is not ours",
            left_alone.join(" and ")
        )),
    }
}

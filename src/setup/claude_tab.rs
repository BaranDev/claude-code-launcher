use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::setup::ccl::{find_install_dir, find_installed_exe};
use crate::setup::profile::{CLAUDE_PROFILE_GUID, build_launch_expression, find_fragment_path};

pub fn should_reopen_in_claude_tab(
    read_env: &dyn Fn(&str) -> String,
    fragment_text: &str,
    terminal_settings_text: &str,
    installed_exe: &Path,
) -> bool {
    if read_env("WT_SESSION").is_empty() {
        return false;
    }
    if !read_env("TERM_PROGRAM").is_empty() || !read_env("TERMINAL_EMULATOR").is_empty() {
        return false;
    }
    let profile_id = read_env("WT_PROFILE_ID");
    if profile_id.is_empty() || profile_id.eq_ignore_ascii_case(CLAUDE_PROFILE_GUID) {
        return false;
    }
    if !terminal_settings_text.contains(CLAUDE_PROFILE_GUID) {
        return false;
    }
    is_profile_launching(fragment_text, installed_exe)
}

fn is_profile_launching(fragment_text: &str, exe: &Path) -> bool {
    let Ok(fragment) = serde_json::from_str::<Value>(fragment_text) else {
        return false;
    };
    fragment["profiles"][0]["commandline"]
        .as_str()
        .is_some_and(|line| line.contains(&build_launch_expression(exe)))
}

pub(super) fn is_exe_inside(exe: &Path, folder: &Path) -> bool {
    let exe_folder = exe
        .parent()
        .and_then(|parent| fs::canonicalize(parent).ok());
    exe_folder.is_some() && exe_folder == fs::canonicalize(folder).ok()
}

pub(super) fn read_terminal_settings(local_app_data: &Path) -> String {
    let packaged = fs::read_dir(local_app_data.join("Packages"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("Microsoft.WindowsTerminal")
        })
        .map(|entry| entry.path().join("LocalState").join("settings.json"));
    let unpackaged = local_app_data
        .join("Microsoft")
        .join("Windows Terminal")
        .join("settings.json");
    packaged
        .chain([unpackaged])
        .filter_map(|path| fs::read_to_string(path).ok())
        .collect()
}

fn read_env_text(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

pub fn try_reopen_in_claude_tab() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let Some(home) = crate::app::find_home_dir() else {
        return false;
    };
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("AppData").join("Local"));
    let install_dir = find_install_dir(true, &home, Some(&local_app_data));
    let Some(installed_exe) = find_installed_exe(&install_dir, true) else {
        return false;
    };
    let Ok(running_exe) = std::env::current_exe() else {
        return false;
    };
    if !is_exe_inside(&running_exe, &install_dir) {
        return false;
    }
    let fragment_text = fs::read_to_string(find_fragment_path(&local_app_data)).unwrap_or_default();
    let terminal_settings_text = read_terminal_settings(&local_app_data);
    if !should_reopen_in_claude_tab(
        &read_env_text,
        &fragment_text,
        &terminal_settings_text,
        &installed_exe,
    ) {
        return false;
    }
    Command::new("wt.exe")
        .args(["-w", "0", "new-tab", "-p", CLAUDE_PROFILE_GUID])
        .spawn()
        .is_ok()
}

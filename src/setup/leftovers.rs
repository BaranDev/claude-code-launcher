use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::log::log_event;
use crate::setup::aside::remove_aside_copies;
use crate::setup::env::SetupEnv;

const SCOPE: &str = "@barandev";
const PACKAGE: &str = "claude-launcher";

fn is_older_than(path: &Path, age: Duration) -> bool {
    fs::symlink_metadata(path)
        .and_then(|meta| meta.modified())
        .is_ok_and(|time| time.elapsed().is_ok_and(|elapsed| elapsed > age))
}

fn is_npm_leftover(name: &str) -> bool {
    let rest = name
        .strip_prefix('.')
        .and_then(|name| name.strip_prefix(PACKAGE))
        .and_then(|rest| rest.rsplit_once('-'));
    rest.is_some_and(|(platform, code)| {
        let is_ours = platform.is_empty() || platform.starts_with('-');
        is_ours && code.len() == 8 && code.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

pub(super) fn list_npm_leftovers(exe: &Path, settled_for: Duration) -> Vec<PathBuf> {
    let scopes = exe
        .ancestors()
        .filter(|folder| folder.file_name().is_some_and(|name| name == SCOPE));
    let mut found: Vec<PathBuf> = scopes
        .filter(|scope| {
            let runs_from = exe
                .strip_prefix(scope)
                .ok()
                .and_then(|rest| rest.iter().next());
            runs_from.is_some_and(|package| is_older_than(&scope.join(package), settled_for))
        })
        .filter_map(|scope| fs::read_dir(scope).ok())
        .flat_map(|entries| entries.flatten())
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| is_npm_leftover(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

pub(super) fn list_half_written_files(launcher_dir: &Path, age: Duration) -> Vec<PathBuf> {
    let names = [
        "settings.toml.tmp",
        "groups.toml.tmp",
        "saved-tabs.toml.tmp",
        "moved-folders.toml.tmp",
        "deleted.toml.tmp",
        "tab-marks.toml.tmp",
        "profiles.toml.tmp",
        "update-check.json.tmp",
        "updating.lock",
        "cache/chat-index.json.tmp",
    ];
    names
        .iter()
        .map(|name| launcher_dir.join(name))
        .filter(|path| path.is_file() && is_older_than(path, age))
        .collect()
}

pub fn remove_leftovers(launcher_dir: &Path) {
    let day = Duration::from_secs(24 * 60 * 60);
    let half_written = list_half_written_files(launcher_dir, day);
    let env = SetupEnv::detect(launcher_dir);
    let npm = env
        .current_exe
        .as_deref()
        .map(|exe| list_npm_leftovers(exe, Duration::from_secs(10 * 60)))
        .unwrap_or_default();
    let removed_files = half_written
        .iter()
        .filter(|path| fs::remove_file(path).is_ok())
        .count();
    let removed_folders = npm
        .iter()
        .filter(|path| fs::remove_dir_all(path).is_ok())
        .count();
    if removed_files + removed_folders > 0 {
        log_event(
            launcher_dir,
            &format!("leftovers files={removed_files} npm={removed_folders}"),
        );
    }
    let is_updating = launcher_dir.join("updating.lock").exists();
    if !env.is_windows || is_updating {
        return;
    }
    for name in ["claude-launcher.exe", "ccl.exe"] {
        let exe = env.find_install_dir().join(name);
        if exe.is_file() {
            remove_aside_copies(&exe);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn only_our_own_npm_leftovers_have_a_matching_name() {
        for name in [
            ".claude-launcher-ROmeqRoY",
            ".claude-launcher-win32-x64-a1B2c3D4",
        ] {
            assert!(is_npm_leftover(name), "{name}");
        }
        for name in [
            "claude-launcher",
            "claude-launcher-win32-x64",
            ".claude-launcher",
            ".claude-launcher-short",
            ".claude-launchers-ROmeqRoY",
            ".other-ROmeqRoY",
        ] {
            assert!(!is_npm_leftover(name), "{name}");
        }
    }

    #[test]
    fn npm_leftovers_go_only_next_to_the_copy_that_runs_and_not_during_an_install() {
        let root = tempfile::tempdir().unwrap();
        let scope = root.path().join("node_modules").join(SCOPE);
        let bin = scope.join(PACKAGE).join("bin");
        let leftover = scope.join(".claude-launcher-ROmeqRoY");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(leftover.join("node_modules")).unwrap();
        fs::create_dir_all(scope.join("claude-launcher-extra")).unwrap();
        let exe = bin.join("claude-launcher.exe");
        let find = |settled_for| list_npm_leftovers(&exe, settled_for);
        assert_eq!(find(Duration::from_secs(600)), Vec::<PathBuf>::new());
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(find(Duration::ZERO), [leftover]);
        let elsewhere = root.path().join("bin").join("claude-launcher.exe");
        assert!(list_npm_leftovers(&elsewhere, Duration::ZERO).is_empty());
    }

    #[test]
    fn half_written_files_go_after_a_day_and_real_ones_stay() {
        let launcher = tempfile::tempdir().unwrap();
        let write = |name: &str, hours: u64| {
            let path = launcher.path().join(name);
            fs::write(&path, "x").unwrap();
            let time = SystemTime::now() - Duration::from_secs(hours * 3600);
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(time).unwrap();
            path
        };
        let old = write("settings.toml.tmp", 48);
        write("groups.toml.tmp", 1);
        write("settings.toml", 48);
        write("mine.toml.tmp", 48);
        let day = Duration::from_secs(24 * 60 * 60);
        assert_eq!(list_half_written_files(launcher.path(), day), [old]);
    }
}

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::claude_folder::list_other_folders;
use super::profile::find_fragment_path;
use super::uninstall::{Targets, build_cleanup_script};
use crate::chats::trash::list_trashed_chats;
use crate::features::tab_status::global::write_global_hooks;

const HOOK: &str = "\"C:/tools/claude-launcher.exe\" hook";

fn make_targets(root: &Path, is_windows: bool) -> Targets {
    let claude_dir = root.join("home").join(".claude");
    let install_dir = match is_windows {
        true => root.join("local").join("Programs").join("claude-launcher"),
        false => root.join("home").join(".local").join("bin"),
    };
    Targets {
        is_windows,
        launcher_dir: claude_dir.join("launcher"),
        claude_dir,
        install_dir,
        local_app_data: root.join("local"),
        should_remove_title_env: true,
        has_path_entry: is_windows,
        npm_bin_dir: None,
        other_folders: Vec::new(),
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn set_up_everything(targets: &Targets) {
    write(
        &targets.claude_dir.join("settings.json"),
        r#"{"model": "opus"}"#,
    );
    write_global_hooks(&targets.claude_dir, HOOK).unwrap();
    write(
        &targets.launcher_dir.join("settings.toml"),
        "skin = \"mine\"",
    );
    write(&targets.launcher_dir.join("skins/mine/skin.toml"), "");
    write(&find_fragment_path(&targets.local_app_data), "{}");
    for name in [
        "claude-launcher.exe",
        "ccl.exe",
        "ccl.exe.old",
        "ccl.exe.0a1b2c3d.old",
        "claude-launcher.exe.89abcdef.old",
    ] {
        write(&targets.install_dir.join(name), "binary");
    }
}

#[test]
fn a_clean_machine_has_nothing_to_remove() {
    let root = TempDir::new().unwrap();
    let mut targets = make_targets(root.path(), true);
    targets.has_path_entry = false;
    assert!(targets.list_leftovers().is_empty());
}

#[test]
fn everything_is_listed_before_removal() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    set_up_everything(&targets);
    let listed = targets.list_leftovers().join("\n");
    for expected in [
        "tab status hooks in",
        "settings.json.launcher-backup",
        "(settings, skins, saved tabs, cache)",
        "Windows Terminal profile",
        "claude-launcher.exe",
        "ccl.exe.old",
        "ccl.exe.0a1b2c3d.old",
        "claude-launcher.exe.89abcdef.old",
        "PATH entry",
    ] {
        assert!(
            listed.contains(expected),
            "{expected} missing from:\n{listed}"
        );
    }
}

#[test]
fn removal_leaves_only_the_user_settings_behind() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    set_up_everything(&targets);
    let removed_from_path = RefCell::new(Vec::<PathBuf>::new());
    let removal = targets.remove_leftovers(&|dir| {
        removed_from_path.borrow_mut().push(dir.to_path_buf());
        Ok(())
    });
    assert!(removal.errors.is_empty(), "{:?}", removal.errors);
    assert!(removal.busy.is_empty());
    assert_eq!(
        read_json(&targets.claude_dir.join("settings.json")),
        json!({"model": "opus"})
    );
    let leftovers: Vec<_> = fs::read_dir(&targets.claude_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, ["settings.json"]);
    assert!(!find_fragment_path(&targets.local_app_data).exists());
    assert!(
        !find_fragment_path(&targets.local_app_data)
            .parent()
            .unwrap()
            .exists()
    );
    assert!(!targets.install_dir.exists());
    assert_eq!(
        *removed_from_path.borrow(),
        std::slice::from_ref(&targets.install_dir)
    );
    let mut again = make_targets(root.path(), true);
    again.has_path_entry = false;
    assert!(again.list_leftovers().is_empty());
}

#[test]
fn a_title_env_the_user_set_stays() {
    let root = TempDir::new().unwrap();
    let mut targets = make_targets(root.path(), true);
    targets.should_remove_title_env = false;
    write(
        &targets.claude_dir.join("settings.json"),
        r#"{"env": {"CLAUDE_CODE_DISABLE_TERMINAL_TITLE": "1"}}"#,
    );
    write_global_hooks(&targets.claude_dir, HOOK).unwrap();
    let removal = targets.remove_leftovers(&|_| Ok(()));
    assert!(removal.errors.is_empty(), "{:?}", removal.errors);
    assert_eq!(
        read_json(&targets.claude_dir.join("settings.json")),
        json!({"env": {"CLAUDE_CODE_DISABLE_TERMINAL_TITLE": "1"}})
    );
}

#[test]
fn broken_settings_json_without_our_hooks_is_left_alone() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    write(&targets.claude_dir.join("settings.json"), "{ not json");
    write(&targets.launcher_dir.join("settings.toml"), "");
    let removal = targets.remove_leftovers(&|_| Ok(()));
    assert!(removal.errors.is_empty(), "{:?}", removal.errors);
    assert_eq!(
        fs::read_to_string(targets.claude_dir.join("settings.json")).unwrap(),
        "{ not json"
    );
}

#[test]
fn hooks_in_settings_that_cannot_be_read_are_reported() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    let settings = targets.claude_dir.join("settings.json");
    write_global_hooks(&targets.claude_dir, HOOK).unwrap();
    let with_hooks = fs::read_to_string(&settings).unwrap();
    write(&settings, &format!("{with_hooks} oops"));
    let removal = targets.remove_leftovers(&|_| Ok(()));
    assert_eq!(removal.errors.len(), 1, "{:?}", removal.errors);
    assert!(removal.errors[0].contains("hooks stayed"));
    write(&settings, &format!("\u{feff}{with_hooks}"));
    let removal = targets.remove_leftovers(&|_| Ok(()));
    assert!(removal.errors.is_empty(), "{:?}", removal.errors);
    let left = fs::read_to_string(&settings).unwrap();
    assert!(!left.contains("claude-launcher"), "{left}");
}

#[test]
fn unix_bin_folder_keeps_files_that_are_not_ours() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), false);
    write(&targets.install_dir.join("claude-launcher"), "binary");
    write(&targets.install_dir.join("ccl"), "someone else's ccl");
    write(&targets.install_dir.join("other-tool"), "keep");
    let listed = targets.list_leftovers();
    assert_eq!(listed.len(), 1, "{listed:?}");
    let removal = targets.remove_leftovers(&|_| panic!("unix has no PATH entry"));
    assert!(removal.errors.is_empty(), "{:?}", removal.errors);
    assert!(!targets.install_dir.join("claude-launcher").exists());
    assert!(targets.install_dir.join("ccl").exists());
    assert!(targets.install_dir.join("other-tool").exists());
}

#[cfg(unix)]
#[test]
fn unix_ccl_link_to_the_launcher_is_ours() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), false);
    write(&targets.install_dir.join("claude-launcher"), "binary");
    std::os::unix::fs::symlink("claude-launcher", targets.install_dir.join("ccl")).unwrap();
    assert_eq!(targets.list_install_files().len(), 2);
    let removal = targets.remove_leftovers(&|_| Ok(()));
    assert!(removal.errors.is_empty(), "{:?}", removal.errors);
    assert!(fs::symlink_metadata(targets.install_dir.join("ccl")).is_err());
    assert!(targets.install_dir.exists());
}

#[test]
fn cleanup_script_waits_for_the_launcher_then_removes_quoted_paths() {
    let busy = [PathBuf::from("C:/Users/o'brien/ccl.exe")];
    let script = build_cleanup_script(42, &busy, Path::new("C:/Users/o'brien"));
    assert!(script.starts_with("Wait-Process -Id 42 "), "{script}");
    assert!(
        script.contains("Remove-Item -LiteralPath 'C:/Users/o''brien/ccl.exe' -Force"),
        "{script}"
    );
    assert!(
        script.contains("[IO.Directory]::Delete('C:/Users/o''brien')"),
        "{script}"
    );
}

fn set_up_launcher_folder(targets: &Targets) {
    write(
        &targets.launcher_dir.join("settings.toml"),
        "skin = \"mine\"\nwelcome_done = true",
    );
    write(&targets.launcher_dir.join("tab-hooks.json"), "{}");
    write(&targets.launcher_dir.join("cache/picture.bin"), "pixels");
    write(&targets.launcher_dir.join("assets/icon.png"), "icon");
    write(&targets.launcher_dir.join("skins/mine/skin.toml"), "");
}

fn list_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn reset_keeps_assets_skins_and_the_install() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    set_up_everything(&targets);
    set_up_launcher_folder(&targets);
    assert!(targets.has_skins());
    let errors = targets.reset_launcher(true);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(list_names(&targets.launcher_dir), ["assets", "skins"]);
    assert_eq!(
        read_json(&targets.claude_dir.join("settings.json")),
        json!({"model": "opus"})
    );
    assert!(
        !targets
            .claude_dir
            .join("settings.json.launcher-backup")
            .exists()
    );
    assert!(find_fragment_path(&targets.local_app_data).exists());
    assert!(targets.install_dir.join("ccl.exe").exists());
}

#[test]
fn reset_without_keeping_skins_leaves_only_assets() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    set_up_launcher_folder(&targets);
    let errors = targets.reset_launcher(false);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(list_names(&targets.launcher_dir), ["assets"]);
    assert!(!targets.has_skins());
}

#[test]
fn reset_on_a_fresh_machine_does_nothing() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    assert!(targets.reset_launcher(false).is_empty());
    assert!(!targets.launcher_dir.exists());
}

#[test]
fn uninstall_removes_the_npm_shims_the_launcher_wrote_and_keeps_npms_own() {
    let root = TempDir::new().unwrap();
    let mut targets = make_targets(root.path(), true);
    let bin = root.path().join("npm");
    write(
        &bin.join("claude-launcher.cmd"),
        "@barandev\\claude-launcher",
    );
    write(&bin.join("ccl.ps1"), "@barandev/claude-launcher");
    crate::setup::ccl_npm::write_npm_ccl(&bin, true).unwrap();
    write(&bin.join("ccl.ps1"), "@barandev/claude-launcher");
    targets.npm_bin_dir = Some(bin.clone());
    let listed = targets.list_install_files();
    assert!(listed.contains(&bin.join("ccl.cmd")));
    assert!(listed.contains(&bin.join("ccl")));
    assert!(!listed.contains(&bin.join("ccl.ps1")));
    targets.remove_leftovers(&|_| Ok(()));
    assert!(!bin.join("ccl.cmd").exists());
    assert!(bin.join("ccl.ps1").is_file());
    assert!(bin.join("claude-launcher.cmd").is_file());
}

#[test]
fn aside_copies_are_listed_even_when_the_exe_is_gone() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    write(&targets.install_dir.join("ccl.exe.0a1b2c3d.old"), "binary");
    write(&targets.install_dir.join("ccl.exe.keep"), "mine");
    assert_eq!(
        targets.list_install_files(),
        [targets.install_dir.join("ccl.exe.0a1b2c3d.old")]
    );
}

#[test]
fn deleted_chats_survive_a_reset_and_are_named_before_an_uninstall() {
    let root = tempfile::tempdir().unwrap();
    let targets = make_targets(root.path(), true);
    let transcript = root.path().join("abc.jsonl");
    fs::write(&transcript, "{}").unwrap();
    let chat = crate::chats::Chat {
        id: "abc".to_string(),
        transcript,
        ..crate::chats::Chat::default()
    };
    crate::chats::trash::move_to_trash(&targets.launcher_dir, &chat, 0).unwrap();
    targets.reset_launcher(false);
    assert_eq!(list_trashed_chats(&targets.launcher_dir).len(), 1);
    let listed = targets.list_leftovers().join("\n");
    assert!(listed.contains("1 deleted chat you could still bring back"));
}

#[test]
fn an_uninstall_also_cleans_the_folders_of_other_profiles() {
    let root = TempDir::new().unwrap();
    let mut targets = make_targets(root.path(), true);
    set_up_everything(&targets);
    let home = root.path().join("home");
    let (work, unused) = (home.join(".claude-work"), home.join(".claude-unused"));
    write(&work.join("settings.json"), r#"{"model": "opus"}"#);
    write_global_hooks(&work, HOOK).unwrap();
    write(
        &work.join("launcher/settings.toml"),
        "added_title_env = true",
    );
    write(&work.join("projects/a/b.jsonl"), "a chat");
    write(&unused.join("launcher/settings.toml"), "");
    write(&home.join(".claude-other-tool/data.txt"), "not ours");
    write(&home.join("launcher/settings.toml"), "not ours");
    targets.other_folders = list_other_folders(&home, &targets.claude_dir);
    let listed = targets.list_leftovers().join("\n");
    for folder in [&work, &unused] {
        let line = folder.join("launcher").display().to_string();
        assert!(listed.contains(&line), "{line} missing from:\n{listed}");
    }
    let removal = targets.remove_leftovers(&|_| Ok(()));
    assert!(removal.errors.is_empty(), "{:?}", removal.errors);
    assert_eq!(
        list_names(&home),
        [".claude", ".claude-other-tool", ".claude-work", "launcher"]
    );
    assert_eq!(list_names(&work), ["projects", "settings.json"]);
    assert_eq!(
        read_json(&work.join("settings.json")),
        json!({"model": "opus"})
    );
    let kept = targets.describe_kept_folders();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].starts_with(&work.display().to_string()));
}

#[test]
fn a_reset_keeps_groups_saved_tabs_and_moved_folders() {
    let root = TempDir::new().unwrap();
    let targets = make_targets(root.path(), true);
    let kept = ["groups.toml", "moved-folders.toml", "saved-tabs.toml"];
    for name in kept.iter().chain(&["settings.toml", "tab-marks.toml"]) {
        write(&targets.launcher_dir.join(name), "");
    }
    assert!(targets.reset_launcher(false).is_empty());
    assert_eq!(list_names(&targets.launcher_dir), kept);
}

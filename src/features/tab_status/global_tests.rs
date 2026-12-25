use std::fs;

use serde_json::{Value, json};

use super::build_hooks_json;
use super::global::*;

const COMMAND: &str = "\"/x/claude-launcher\" hook";

fn user_settings() -> Value {
    json!({
        "model": "x",
        "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "my-script" }] }] },
        "env": { "A": "1" }
    })
}

fn count_ours(value: &Value) -> usize {
    value["hooks"]
        .as_object()
        .map(|hooks| {
            hooks
                .values()
                .flat_map(|groups| groups.as_array().unwrap())
                .flat_map(|group| group["hooks"].as_array().unwrap())
                .filter(|hook| {
                    is_launcher_hook_command(hook["command"].as_str().unwrap_or_default())
                })
                .count()
        })
        .unwrap_or(0)
}

#[test]
fn recognizes_our_hook_commands() {
    assert!(is_launcher_hook_command(
        "\"C:/x/claude-launcher.exe\" hook"
    ));
    assert!(is_launcher_hook_command("\"/x/claude-launcher\" hook"));
    assert!(is_launcher_hook_command(
        "\"/x/.claude-launcher-a1/bin/claude-launcher (deleted)\" hook"
    ));
    assert!(!is_launcher_hook_command("my-script"));
    assert!(!is_launcher_hook_command("\"/x/claude-launcher\" other"));
}

#[test]
fn adding_keeps_the_user_settings_and_adds_every_event() {
    let (merged, added_env) = add_launcher_hooks(user_settings(), COMMAND).unwrap();
    assert_eq!(merged["model"], "x");
    assert_eq!(merged["env"]["A"], "1");
    assert_eq!(merged["env"]["CLAUDE_CODE_DISABLE_TERMINAL_TITLE"], "1");
    assert!(added_env);
    let stop = merged["hooks"]["Stop"].as_array().unwrap();
    assert_eq!(stop[0]["hooks"][0]["command"], "my-script");
    let ours = build_hooks_json(COMMAND);
    let events = ours["hooks"].as_object().unwrap();
    assert!(events.contains_key("SessionEnd"));
    for event in events.keys() {
        assert!(merged["hooks"][event].is_array(), "{event}");
    }
    assert_eq!(count_ours(&merged), events.len());
}

#[test]
fn adding_twice_adds_no_duplicates() {
    let (once, _) = add_launcher_hooks(user_settings(), COMMAND).unwrap();
    let (twice, added_env) = add_launcher_hooks(once.clone(), COMMAND).unwrap();
    assert_eq!(once, twice);
    assert!(!added_env);
}

#[test]
fn adding_with_a_new_command_rewrites_only_our_entries() {
    let (once, _) = add_launcher_hooks(user_settings(), COMMAND).unwrap();
    let (moved, _) = add_launcher_hooks(once, "\"/y/claude-launcher\" hook").unwrap();
    let text = moved.to_string();
    assert!(!text.contains("/x/claude-launcher"));
    assert!(text.contains("/y/claude-launcher"));
    assert!(text.contains("my-script"));
}

#[test]
fn an_existing_title_env_key_is_left_alone() {
    let mut user = user_settings();
    user["env"]["CLAUDE_CODE_DISABLE_TERMINAL_TITLE"] = json!("0");
    let (merged, added_env) = add_launcher_hooks(user, COMMAND).unwrap();
    assert_eq!(merged["env"]["CLAUDE_CODE_DISABLE_TERMINAL_TITLE"], "0");
    assert!(!added_env);
}

#[test]
fn removing_takes_only_our_entries() {
    let (merged, _) = add_launcher_hooks(user_settings(), COMMAND).unwrap();
    let kept = remove_launcher_hooks(merged.clone(), false);
    assert_eq!(count_ours(&kept), 0);
    assert_eq!(kept["hooks"]["Stop"][0]["hooks"][0]["command"], "my-script");
    assert_eq!(kept["hooks"].as_object().unwrap().len(), 1);
    assert_eq!(kept["env"]["CLAUDE_CODE_DISABLE_TERMINAL_TITLE"], "1");
    let cleaned = remove_launcher_hooks(merged, true);
    assert_eq!(cleaned, user_settings());
}

#[test]
fn removing_drops_an_emptied_hooks_object_and_env_object() {
    let (merged, _) = add_launcher_hooks(json!({}), COMMAND).unwrap();
    assert_eq!(remove_launcher_hooks(merged, true), json!({}));
}

#[test]
fn removing_from_a_mixed_group_keeps_the_users_hook() {
    let mixed = json!({ "hooks": { "Stop": [{ "hooks": [
        { "type": "command", "command": "my-script" },
        { "type": "command", "command": COMMAND }
    ] }] } });
    let cleaned = remove_launcher_hooks(mixed, false);
    let hooks = cleaned["hooks"]["Stop"][0]["hooks"].as_array().unwrap();
    assert_eq!(hooks.len(), 1);
    assert_eq!(hooks[0]["command"], "my-script");
}

#[test]
fn removing_leaves_an_untouched_empty_user_list_alone() {
    let user = json!({ "hooks": { "Stop": [] }, "env": {} });
    assert_eq!(remove_launcher_hooks(user.clone(), true), user);
}

#[test]
fn adding_to_the_wrong_shapes_is_an_error() {
    assert!(add_launcher_hooks(json!([1]), COMMAND).is_err());
    assert!(add_launcher_hooks(json!({ "hooks": [] }), COMMAND).is_err());
    assert!(add_launcher_hooks(json!({ "hooks": { "Stop": "x" } }), COMMAND).is_err());
}

#[test]
fn writing_creates_a_missing_file_without_a_backup() {
    let claude = tempfile::tempdir().unwrap();
    assert!(write_global_hooks(claude.path(), COMMAND).unwrap());
    let written: Value =
        serde_json::from_str(&fs::read_to_string(claude.path().join("settings.json")).unwrap())
            .unwrap();
    assert!(count_ours(&written) > 0);
    assert!(!claude.path().join("settings.json.launcher-backup").exists());
}

#[test]
fn writing_backs_up_an_existing_file_once() {
    let claude = tempfile::tempdir().unwrap();
    let original = "{\n  \"model\": \"x\"\n}\n";
    fs::write(claude.path().join("settings.json"), original).unwrap();
    write_global_hooks(claude.path(), COMMAND).unwrap();
    let backup = claude.path().join("settings.json.launcher-backup");
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);
    write_global_hooks(claude.path(), "\"/y/claude-launcher\" hook").unwrap();
    assert_eq!(fs::read_to_string(&backup).unwrap(), original);
    assert!(!claude.path().join("settings.json.launcher-tmp").exists());
}

#[test]
fn writing_keeps_the_key_order_of_the_user_file() {
    let claude = tempfile::tempdir().unwrap();
    fs::write(
        claude.path().join("settings.json"),
        "{\"zeta\":1,\"alpha\":2}",
    )
    .unwrap();
    write_global_hooks(claude.path(), COMMAND).unwrap();
    let text = fs::read_to_string(claude.path().join("settings.json")).unwrap();
    assert!(text.find("zeta").unwrap() < text.find("alpha").unwrap());
    assert!(text.contains("\n  \"zeta\": 1"));
}

#[test]
fn an_unchanged_file_is_not_rewritten_or_backed_up() {
    let claude = tempfile::tempdir().unwrap();
    write_global_hooks(claude.path(), COMMAND).unwrap();
    write_global_hooks(claude.path(), COMMAND).unwrap();
    assert!(!claude.path().join("settings.json.launcher-backup").exists());
}

#[test]
fn a_file_that_does_not_parse_is_left_alone() {
    let claude = tempfile::tempdir().unwrap();
    let path = claude.path().join("settings.json");
    fs::write(&path, "{ not json").unwrap();
    assert!(write_global_hooks(claude.path(), COMMAND).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    assert!(remove_global_hooks(claude.path(), true).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    assert!(!claude.path().join("settings.json.launcher-backup").exists());
}

#[test]
fn a_wrong_shape_writes_nothing() {
    let claude = tempfile::tempdir().unwrap();
    let path = claude.path().join("settings.json");
    fs::write(&path, "{\"hooks\":[]}").unwrap();
    assert!(write_global_hooks(claude.path(), COMMAND).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{\"hooks\":[]}");
}

#[test]
fn removing_from_a_missing_file_does_nothing() {
    let claude = tempfile::tempdir().unwrap();
    remove_global_hooks(claude.path(), true).unwrap();
    assert!(!claude.path().join("settings.json").exists());
}

#[test]
fn removing_restores_the_user_settings() {
    let claude = tempfile::tempdir().unwrap();
    let path = claude.path().join("settings.json");
    fs::write(&path, serde_json::to_string(&user_settings()).unwrap()).unwrap();
    let added_env = write_global_hooks(claude.path(), COMMAND).unwrap();
    remove_global_hooks(claude.path(), added_env).unwrap();
    let after: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(after, user_settings());
}

#[cfg(unix)]
#[test]
fn writing_keeps_the_file_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let claude = tempfile::tempdir().unwrap();
    let path = claude.path().join("settings.json");
    fs::write(&path, "{}").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    write_global_hooks(claude.path(), COMMAND).unwrap();
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[cfg(unix)]
#[test]
fn writing_through_a_symlink_keeps_the_link() {
    let claude = tempfile::tempdir().unwrap();
    let dotfiles = tempfile::tempdir().unwrap();
    let real = dotfiles.path().join("settings.json");
    fs::write(&real, "{\"model\":\"x\"}").unwrap();
    let link = claude.path().join("settings.json");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    write_global_hooks(claude.path(), COMMAND).unwrap();
    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(fs::read_to_string(&real).unwrap().contains("SessionEnd"));
    let backup = claude.path().join("settings.json.launcher-backup");
    assert!(
        !fs::symlink_metadata(&backup)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_to_string(&backup).unwrap(), "{\"model\":\"x\"}");
    assert!(!dotfiles.path().join("settings.json.launcher-tmp").exists());
}

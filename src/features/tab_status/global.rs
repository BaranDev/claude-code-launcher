use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::build_hooks_json;

const TITLE_ENV: &str = "CLAUDE_CODE_DISABLE_TERMINAL_TITLE";

pub fn is_launcher_hook_command(command: &str) -> bool {
    command.ends_with("claude-launcher\" hook") || command.ends_with("claude-launcher.exe\" hook")
}

fn is_launcher_hook(hook: &Value) -> bool {
    hook["command"]
        .as_str()
        .is_some_and(is_launcher_hook_command)
}

fn remove_ours_from_group(group: &mut Value) -> bool {
    let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
        return false;
    };
    let before = hooks.len();
    hooks.retain(|hook| !is_launcher_hook(hook));
    hooks.len() != before
}

fn has_no_hooks(group: &Value) -> bool {
    group["hooks"].as_array().is_some_and(Vec::is_empty)
}

fn remove_ours_from_event(groups: &mut Vec<Value>) -> bool {
    let mut changed = false;
    groups.retain_mut(|group| {
        let removed = remove_ours_from_group(group);
        changed |= removed;
        !(removed && has_no_hooks(group))
    });
    changed
}

fn remove_ours_from_hooks(hooks: &mut Map<String, Value>) -> bool {
    let mut changed = false;
    hooks.retain(|_, groups| {
        let Some(list) = groups.as_array_mut() else {
            return true;
        };
        let removed = remove_ours_from_event(list);
        changed |= removed;
        !(removed && list.is_empty())
    });
    changed
}

fn remove_hooks_section(root: &mut Map<String, Value>) {
    let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    let changed = remove_ours_from_hooks(hooks);
    if changed && hooks.is_empty() {
        root.remove("hooks");
    }
}

fn remove_title_env(root: &mut Map<String, Value>) {
    let Some(env) = root.get_mut("env").and_then(Value::as_object_mut) else {
        return;
    };
    if env.remove(TITLE_ENV).is_none() {
        return;
    }
    if env.is_empty() {
        root.remove("env");
    }
}

pub fn remove_launcher_hooks(mut user: Value, should_remove_title_env: bool) -> Value {
    let Some(root) = user.as_object_mut() else {
        return user;
    };
    remove_hooks_section(root);
    if should_remove_title_env {
        remove_title_env(root);
    }
    user
}

fn open_section<'a>(
    root: &'a mut Map<String, Value>,
    key: &str,
) -> Result<&'a mut Map<String, Value>, String> {
    root.entry(key)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| format!("\"{key}\" in settings.json is not an object"))
}

fn append_launcher_groups(hooks: &mut Map<String, Value>, command: &str) -> Result<(), String> {
    let ours = build_hooks_json(command);
    let Some(events) = ours["hooks"].as_object() else {
        return Ok(());
    };
    for (event, groups) in events {
        let list = hooks
            .entry(event.as_str())
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| format!("\"hooks.{event}\" in settings.json is not a list"))?;
        list.extend(groups.as_array().cloned().unwrap_or_default());
    }
    Ok(())
}

fn add_title_env(root: &mut Map<String, Value>) -> Result<bool, String> {
    let env = open_section(root, "env")?;
    if env.contains_key(TITLE_ENV) {
        return Ok(false);
    }
    env.insert(TITLE_ENV.to_string(), json!("1"));
    Ok(true)
}

pub fn add_launcher_hooks(user: Value, command: &str) -> Result<(Value, bool), String> {
    let mut user = remove_launcher_hooks(user, false);
    let root = user
        .as_object_mut()
        .ok_or_else(|| "settings.json is not a JSON object".to_string())?;
    append_launcher_groups(open_section(root, "hooks")?, command)?;
    let added_env = add_title_env(root)?;
    Ok((user, added_env))
}

fn find_settings_file(claude_dir: &Path) -> PathBuf {
    claude_dir.join("settings.json")
}

fn read_user_settings(path: &Path) -> Result<Option<Value>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("could not read {}: {error}", path.display())),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("could not parse {}: {error}", path.display()))
}

fn keep_backup(path: &Path) -> Result<(), String> {
    let backup = path.with_file_name("settings.json.launcher-backup");
    if backup.exists() {
        return Ok(());
    }
    fs::copy(path, &backup)
        .map(|_| ())
        .map_err(|error| format!("could not keep a copy at {}: {error}", backup.display()))
}

fn find_real_target(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn create_private_temporary(
    temporary: &Path,
    permissions: Option<fs::Permissions>,
) -> std::io::Result<fs::File> {
    let file = fs::File::create(temporary)?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    Ok(file)
}

fn write_through_temporary(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    let target = find_real_target(path);
    let temporary = target.with_file_name("settings.json.launcher-tmp");
    let permissions = fs::metadata(&target).ok().map(|meta| meta.permissions());
    let failure = |error: std::io::Error| format!("could not write {}: {error}", path.display());
    let written = create_private_temporary(&temporary, permissions)
        .and_then(|mut file| file.write_all(format!("{text}\n").as_bytes()))
        .and_then(|()| fs::rename(&temporary, &target));
    written.map_err(|error| {
        let _ = fs::remove_file(&temporary);
        failure(error)
    })
}

fn save_changed_settings(path: &Path, before: Option<&Value>, after: &Value) -> Result<(), String> {
    if before == Some(after) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    if before.is_some() {
        keep_backup(path)?;
    }
    write_through_temporary(path, after)
}

pub fn write_global_hooks(claude_dir: &Path, command: &str) -> Result<bool, String> {
    let path = find_settings_file(claude_dir);
    let before = read_user_settings(&path)?;
    let start = before.clone().unwrap_or_else(|| json!({}));
    let (after, added_env) = add_launcher_hooks(start, command)?;
    save_changed_settings(&path, before.as_ref(), &after)?;
    Ok(added_env)
}

pub fn has_launcher_changes(claude_dir: &Path, should_remove_title_env: bool) -> bool {
    let Ok(Some(before)) = read_user_settings(&find_settings_file(claude_dir)) else {
        return false;
    };
    remove_launcher_hooks(before.clone(), should_remove_title_env) != before
}

pub fn remove_global_hooks(claude_dir: &Path, should_remove_title_env: bool) -> Result<(), String> {
    let path = find_settings_file(claude_dir);
    let Some(before) = read_user_settings(&path)? else {
        return Ok(());
    };
    let after = remove_launcher_hooks(before.clone(), should_remove_title_env);
    save_changed_settings(&path, Some(&before), &after)
}

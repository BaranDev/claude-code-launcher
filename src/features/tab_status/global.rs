use std::path::Path;

use serde_json::{Map, Value, json};

use super::build_hooks_json;
use crate::setup::claude_settings::{
    find_settings_file, read_user_settings, save_changed_settings,
};

const TITLE_ENV: &str = "CLAUDE_CODE_DISABLE_TERMINAL_TITLE";

pub fn is_launcher_hook_command(command: &str) -> bool {
    [
        "claude-launcher\" hook",
        "claude-launcher.exe\" hook",
        "claude-launcher (deleted)\" hook",
    ]
    .iter()
    .any(|end| command.ends_with(end))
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

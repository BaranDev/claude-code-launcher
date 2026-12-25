use std::path::Path;

use serde_json::{Map, Value, json};

use super::folders::{is_network_path, translate_path};
use super::secrets::{Strictness, scrub_text};
use super::unpack::Change;
use crate::organize::{Organization, TabSets};

const SPLIT_KEYS: [&str; 4] = [
    "env",
    "permissions",
    "enabledPlugins",
    "extraKnownMarketplaces",
];

const HARMLESS_KEYS: [&str; 17] = [
    "$schema",
    "alwaysThinkingEnabled",
    "autoUpdatesChannel",
    "editorMode",
    "effortLevel",
    "fastMode",
    "includeCoAuthoredBy",
    "model",
    "outputStyle",
    "prefersReducedMotion",
    "respectGitignore",
    "showTurnDuration",
    "spinnerTipsEnabled",
    "spinnerVerbs",
    "theme",
    "tui",
    "verbose",
];

pub(super) struct KeyChange {
    pub name: String,
    pub path: Vec<String>,
    pub value: Value,
    pub change: Change,
    pub runs_programs: bool,
}

fn is_blanked_copy(incoming: &str, local: &str) -> bool {
    incoming.is_empty() || incoming == scrub_text(local, Strictness::AnyRandomText)
}

fn fill_blanks(incoming: &mut Value, local: &Value) {
    match (incoming, local) {
        (Value::String(text), Value::String(kept)) if is_blanked_copy(text, kept) => {
            text.clone_from(kept);
        }
        (Value::Object(map), Value::Object(kept)) => {
            for (key, value) in map {
                fill_blanks(value, kept.get(key).unwrap_or(&Value::Null));
            }
        }
        (Value::Array(items), Value::Array(kept)) => {
            for (value, old) in items.iter_mut().zip(kept) {
                fill_blanks(value, old);
            }
        }
        _ => {}
    }
}

fn compare_key(name: String, path: Vec<String>, mut value: Value, root: &Value) -> KeyChange {
    let local = path.iter().try_fold(root, |node, key| node.get(key));
    let change = match local {
        None => Change::Added,
        Some(kept) => {
            fill_blanks(&mut value, kept);
            match *kept == value {
                true => Change::Same,
                false => Change::Changed,
            }
        }
    };
    KeyChange {
        name,
        path,
        value,
        change,
        runs_programs: false,
    }
}

fn holds_command(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.contains_key("command") || map.values().any(holds_command),
        Value::Array(items) => items.iter().any(holds_command),
        _ => false,
    }
}

fn is_program_key(key: &str, value: &Value) -> bool {
    !HARMLESS_KEYS.contains(&key) || holds_command(value)
}

fn compare_setting(key: &str, value: &Value, local: &Value) -> Vec<KeyChange> {
    let runs_programs = is_program_key(key, value);
    let parts = value.as_object().filter(|_| SPLIT_KEYS.contains(&key));
    let is_local_split = local.get(key).is_none_or(Value::is_object);
    let mut changes: Vec<KeyChange> = match parts.filter(|_| is_local_split) {
        Some(map) => map
            .iter()
            .map(|(inner, item)| {
                let name = format!("settings.json, {key}.{inner}");
                let path = vec![key.to_string(), inner.clone()];
                compare_key(name, path, item.clone(), local)
            })
            .collect(),
        None => vec![compare_key(
            format!("settings.json, {key}"),
            vec![key.to_string()],
            value.clone(),
            local,
        )],
    };
    for change in &mut changes {
        change.runs_programs = runs_programs;
    }
    changes
}

pub(super) fn compare_settings(incoming: &Value, local: &Value) -> Vec<KeyChange> {
    incoming
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(key, value)| compare_setting(key, value, local))
        .collect()
}

fn compare_server(name: String, path: Vec<String>, value: &Value, local: &Value) -> KeyChange {
    KeyChange {
        runs_programs: true,
        ..compare_key(name, path, value.clone(), local)
    }
}

pub(super) fn compare_servers(
    incoming: &Value,
    local: &Value,
    folder_map: &[(String, String)],
) -> Vec<KeyChange> {
    let mut changes = Vec::new();
    for (server, value) in incoming["mcpServers"].as_object().into_iter().flatten() {
        let path = vec!["mcpServers".to_string(), server.clone()];
        let name = format!("MCP server {server}");
        changes.push(compare_server(name, path, value, local));
    }
    for (folder, project) in incoming["projects"].as_object().into_iter().flatten() {
        let folder = translate_path(folder, folder_map).unwrap_or_else(|| folder.clone());
        for (server, value) in project["mcpServers"].as_object().into_iter().flatten() {
            let path = ["projects", &folder, "mcpServers", server];
            let path = path.map(str::to_string).to_vec();
            let name = format!("MCP server {server} in {folder}");
            changes.push(compare_server(name, path, value, local));
        }
    }
    changes
}

pub(super) fn set_key(root: &mut Value, path: &[String], value: Value) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };
    let mut node = root;
    for key in parents {
        let Some(map) = node.as_object_mut() else {
            return false;
        };
        node = map.entry(key.clone()).or_insert_with(|| json!({}));
    }
    let Some(map) = node.as_object_mut() else {
        return false;
    };
    map.insert(last.clone(), value);
    true
}

pub(super) fn read_local_json(path: &Path) -> Result<Value, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Value::Object(Map::new()));
        }
        Err(error) => return Err(format!("Could not read {}. {error}", path.display())),
    };
    serde_json::from_slice::<Value>(&bytes)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(|| {
            format!(
                "{} is damaged. Fix it or move it away, then try again.",
                path.display()
            )
        })
}

pub(super) fn merge_saved_tabs(
    local: &TabSets,
    bytes: &[u8],
    folder_map: &[(String, String)],
) -> Result<TabSets, String> {
    let mut incoming: TabSets = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| toml::from_str(text).ok())
        .ok_or_else(|| "This pack holds a damaged saved tabs file.".to_string())?;
    for set in &mut incoming.sets {
        set.chats.retain_mut(|chat| {
            let Some(folder) = translate_path(&chat.folder, folder_map) else {
                return !is_network_path(&chat.folder);
            };
            chat.folder = folder;
            true
        });
    }
    incoming.sets.retain(|set| !set.chats.is_empty());
    let mut merged = local.clone();
    merged.add_missing(&incoming);
    Ok(merged)
}

pub(super) fn merge_organization(local: &Organization, incoming: &Organization) -> Organization {
    let mut merged = local.clone();
    merged
        .favorite_chats
        .extend(incoming.favorite_chats.iter().cloned());
    for group in &incoming.groups {
        let grouped: Vec<&String> = merged.groups.iter().flat_map(|one| &one.members).collect();
        let free: Vec<String> = group
            .members
            .iter()
            .filter(|member| !grouped.contains(member))
            .cloned()
            .collect();
        let existing = merged
            .groups
            .iter_mut()
            .find(|one| one.id == group.id || one.name == group.name);
        match existing {
            Some(target) => target.members.extend(free),
            None if free.is_empty() => {}
            None => merged.groups.push(crate::organize::Group {
                members: free,
                ..group.clone()
            }),
        }
    }
    merged
}

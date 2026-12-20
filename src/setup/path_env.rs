#[cfg(windows)]
use std::path::Path;

#[cfg(windows)]
use super::registry::{self, ValueKind};

fn normalize_entry(entry: &str) -> String {
    entry.trim_end_matches(['\\', '/']).to_lowercase()
}

pub fn append_path_entry(current: &str, entry: &str) -> Option<String> {
    let wanted = normalize_entry(entry);
    let present = current
        .split(';')
        .any(|existing| normalize_entry(existing) == wanted);
    if present {
        return None;
    }
    let kept = current.trim_end_matches(';');
    match kept.is_empty() {
        true => Some(entry.to_string()),
        false => Some(format!("{kept};{entry}")),
    }
}

pub fn remove_path_entry(current: &str, entry: &str) -> Option<String> {
    let wanted = normalize_entry(entry);
    let all: Vec<&str> = current.split(';').collect();
    let kept: Vec<&str> = all
        .iter()
        .copied()
        .filter(|existing| normalize_entry(existing) != wanted)
        .collect();
    (kept.len() != all.len()).then(|| kept.join(";"))
}

#[cfg(windows)]
fn read_user_path(subkey: &str) -> Result<Option<(registry::Key, String, ValueKind)>, String> {
    let key = registry::open_key(subkey)?;
    let found = registry::read_text(&key, "Path")?;
    Ok(found.map(|(text, kind)| (key, text, kind)))
}

#[cfg(windows)]
pub fn is_in_registry_path(subkey: &str, dir: &Path) -> bool {
    let entry = dir.display().to_string();
    matches!(read_user_path(subkey), Ok(Some((_, current, _))) if remove_path_entry(&current, &entry).is_some())
}

#[cfg(windows)]
pub fn remove_from_registry_path(subkey: &str, dir: &Path) -> Result<bool, String> {
    let Some((key, current, kind)) = read_user_path(subkey)? else {
        return Ok(false);
    };
    let Some(updated) = remove_path_entry(&current, &dir.display().to_string()) else {
        return Ok(false);
    };
    registry::write_text(&key, "Path", kind, &updated)?;
    Ok(true)
}

#[cfg(windows)]
pub fn remove_from_user_path(dir: &Path) -> Result<(), String> {
    if remove_from_registry_path("Environment", dir)? {
        registry::broadcast_environment_change();
    }
    Ok(())
}

#[cfg(windows)]
pub fn append_to_registry_path(subkey: &str, dir: &Path) -> Result<bool, String> {
    let key = registry::open_key(subkey)?;
    let (current, kind) = registry::read_text(&key, "Path")?
        .unwrap_or_else(|| (String::new(), ValueKind::Expandable));
    let Some(updated) = append_path_entry(&current, &dir.display().to_string()) else {
        return Ok(false);
    };
    registry::write_text(&key, "Path", kind, &updated)?;
    Ok(true)
}

#[cfg(windows)]
pub fn add_to_user_path(dir: &Path) -> Result<(), String> {
    let wrote = append_to_registry_path("Environment", dir)?;
    if wrote {
        registry::broadcast_environment_change();
    }
    Ok(())
}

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

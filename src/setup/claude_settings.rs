use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub fn find_settings_file(claude_dir: &Path) -> PathBuf {
    claude_dir.join("settings.json")
}

pub fn read_user_settings(path: &Path) -> Result<Option<Value>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("could not read {}: {error}", path.display())),
    };
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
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

pub fn save_changed_settings(
    path: &Path,
    before: Option<&Value>,
    after: &Value,
) -> Result<(), String> {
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

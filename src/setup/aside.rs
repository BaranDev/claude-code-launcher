use std::collections::hash_map::RandomState;
use std::ffi::OsString;
use std::fs;
use std::hash::BuildHasher;
use std::io;
use std::path::{Path, PathBuf};

pub(super) fn is_present(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn add_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn pick_unique_name(path: &Path) -> PathBuf {
    loop {
        let code = RandomState::new().hash_one(std::process::id()) as u32;
        let candidate = add_suffix(path, &format!(".{code:08x}.old"));
        if !is_present(&candidate) {
            return candidate;
        }
    }
}

pub(super) fn is_aside_name(base: &str, candidate: &str) -> bool {
    let Some(rest) = candidate.strip_prefix(base) else {
        return false;
    };
    let Some(middle) = rest.strip_suffix(".old") else {
        return false;
    };
    let is_code = middle.len() == 9
        && middle.starts_with('.')
        && middle[1..]
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    middle.is_empty() || is_code
}

pub(super) fn list_aside_copies(exe: &Path) -> Vec<PathBuf> {
    let (Some(folder), Some(base)) = (exe.parent(), exe.file_name().and_then(|name| name.to_str()))
    else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut copies: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| is_aside_name(base, &entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect();
    copies.sort();
    copies
}

pub(super) fn remove_aside_copies(exe: &Path) {
    for copy in list_aside_copies(exe) {
        let _ = fs::remove_file(copy);
    }
}

pub(super) fn move_aside(target: &Path) -> io::Result<PathBuf> {
    let old = add_suffix(target, ".old");
    let _ = fs::remove_file(&old);
    let aside = match is_present(&old) {
        true => pick_unique_name(target),
        false => old,
    };
    fs::rename(target, &aside)?;
    Ok(aside)
}

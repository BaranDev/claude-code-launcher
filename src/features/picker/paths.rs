use std::path::{Path, PathBuf};

use super::folders::looks_like_path;

pub(super) fn expand_home(typed: &str, home: &Path) -> PathBuf {
    if typed == "~" {
        return home.to_path_buf();
    }
    match typed
        .strip_prefix("~/")
        .or_else(|| typed.strip_prefix("~\\"))
    {
        Some(rest) => home.join(rest),
        None => PathBuf::from(typed),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderTarget {
    Existing(PathBuf),
    Missing(PathBuf),
}

pub fn find_folder_target(input: &str, home: &Path) -> Option<FolderTarget> {
    if !looks_like_path(input) {
        return None;
    }
    let typed = input.trim().trim_matches(['"', '\'']).trim();
    let folder = std::path::absolute(expand_home(typed, home)).ok()?;
    match folder.is_dir() {
        true => Some(FolderTarget::Existing(folder)),
        false => Some(FolderTarget::Missing(folder)),
    }
}

pub fn resolve_folder(input: &str, home: &Path) -> Option<PathBuf> {
    let typed = input.trim().trim_matches(['"', '\'']).trim();
    if typed.is_empty() {
        return None;
    }
    let folder = std::path::absolute(expand_home(typed, home)).ok()?;
    folder.is_dir().then_some(folder)
}

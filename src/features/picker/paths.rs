use std::path::{Path, PathBuf};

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

pub fn resolve_folder(input: &str, home: &Path) -> Option<PathBuf> {
    let typed = input.trim().trim_matches(['"', '\'']).trim();
    if typed.is_empty() {
        return None;
    }
    let folder = std::path::absolute(expand_home(typed, home)).ok()?;
    folder.is_dir().then_some(folder)
}

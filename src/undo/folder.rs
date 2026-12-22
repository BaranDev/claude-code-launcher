use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn resolve_path(path: &Path) -> PathBuf {
    let Ok(real) = fs::canonicalize(path) else {
        return resolve_missing_path(path);
    };
    strip_verbatim_prefix(real)
}

fn resolve_missing_path(path: &Path) -> PathBuf {
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => resolve_path(parent).join(name),
        _ => path.to_path_buf(),
    }
}

fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{share}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(plain) => PathBuf::from(plain),
        None => path,
    }
}

pub(super) fn build_folder_key(folder: &Path) -> String {
    let text = resolve_path(folder).to_string_lossy().into_owned();
    match cfg!(windows) {
        true => text.to_lowercase(),
        false => text,
    }
}

pub(super) fn check_folder_is_allowed(
    launcher_dir: &Path,
    folder: &Path,
    home: Option<&Path>,
) -> Result<PathBuf, String> {
    if !folder.is_dir() {
        return Err("That folder does not exist. Pick a project folder.".to_string());
    }
    let real = resolve_path(folder);
    if real.parent().is_none() {
        return Err("Undo does not work on a whole drive. Pick a project folder.".to_string());
    }
    let key = PathBuf::from(build_folder_key(&real));
    let is_home = home.is_some_and(|home| Path::new(&build_folder_key(home)) == key);
    if is_home {
        return Err("Undo does not work on your home folder. Pick a project folder.".to_string());
    }
    if Path::new(&build_folder_key(launcher_dir)).starts_with(&key) {
        return Err(
            "This folder holds the launcher's own files, so undo is off here. Pick a project folder."
                .to_string(),
        );
    }
    Ok(real)
}

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::{
    BUILTIN_LOGO_PNG, BUILTIN_SKIN_TOML, SkinEntry, is_builtin_skin_name, list_builtin_skins,
    read_builtin_author, read_skin_package_summary, try_load_skin, write_skin_package,
};

const MAX_NAME_LENGTH: usize = 40;

fn build_entry(name: &str, launcher_dir: &Path) -> SkinEntry {
    let package = launcher_dir.join("skins").join(format!("{name}.cclskin"));
    let loaded = match package.is_file() {
        true => read_skin_package_summary(&package),
        false => try_load_skin(name, launcher_dir),
    };
    match loaded {
        Ok((skin, issues)) => SkinEntry {
            name: name.to_string(),
            author: skin.author,
            builtin: false,
            issues,
        },
        Err(issue) => SkinEntry {
            name: name.to_string(),
            author: String::new(),
            builtin: false,
            issues: vec![issue],
        },
    }
}

fn find_skin_names(launcher_dir: &Path) -> Vec<String> {
    let Ok(listing) = fs::read_dir(launcher_dir.join("skins")) else {
        return Vec::new();
    };
    let mut names: BTreeSet<String> = BTreeSet::new();
    for found in listing.flatten() {
        let path = found.path();
        let is_package = path.is_file() && path.extension().is_some_and(|ext| ext == "cclskin");
        let name = match (is_package, path.join("skin.toml").is_file()) {
            (true, _) => path.file_stem(),
            (false, true) => path.file_name(),
            (false, false) => None,
        };
        names.extend(name.and_then(|name| name.to_str()).map(str::to_string));
    }
    names.into_iter().take(200).collect()
}

fn build_builtin_entry(name: &str, folder_names: &[String], launcher_dir: &Path) -> SkinEntry {
    if folder_names.iter().any(|folder_name| folder_name == name) {
        return build_entry(name, launcher_dir);
    }
    SkinEntry {
        name: name.to_string(),
        author: read_builtin_author(name),
        builtin: true,
        issues: Vec::new(),
    }
}

pub fn list_skins(launcher_dir: &Path) -> Vec<SkinEntry> {
    let names = find_skin_names(launcher_dir);
    let builtin_entries = list_builtin_skins()
        .iter()
        .map(|(name, _)| build_builtin_entry(name, &names, launcher_dir));
    let folder_entries = names
        .iter()
        .filter(|name| !is_builtin_skin_name(name))
        .map(|name| build_entry(name, launcher_dir));
    builtin_entries.chain(folder_entries).collect()
}

pub(super) fn is_valid_new_name(name: &str) -> bool {
    let is_allowed = |glyph: char| glyph.is_ascii_alphanumeric() || glyph == '-' || glyph == '_';
    (1..=MAX_NAME_LENGTH).contains(&name.chars().count())
        && name.chars().all(is_allowed)
        && !is_device_name(name)
}

fn is_device_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let numbered = |prefix: &str| {
        lower
            .strip_prefix(prefix)
            .is_some_and(|rest| matches!(rest.as_bytes(), [b'1'..=b'9']))
    };
    matches!(lower.as_str(), "con" | "nul" | "aux" | "prn") || numbered("com") || numbered("lpt")
}

pub fn check_new_skin_name(name: &str, launcher_dir: &Path) -> Result<(), String> {
    if !is_valid_new_name(name) {
        return Err(format!(
            "`{name}` is not a valid skin name. Use 1 to {MAX_NAME_LENGTH} letters, digits, - or _."
        ));
    }
    let skins_dir = launcher_dir.join("skins");
    let package = skins_dir.join(format!("{name}.cclskin"));
    if skins_dir.join(name).exists() || package.exists() {
        return Err(format!("{} already exists", package.display()));
    }
    Ok(())
}

pub fn new_skin(name: &str, launcher_dir: &Path) -> Result<PathBuf, String> {
    check_new_skin_name(name, launcher_dir)?;
    let skins_dir = launcher_dir.join("skins");
    let package = skins_dir.join(format!("{name}.cclskin"));
    fs::create_dir_all(&skins_dir)
        .map_err(|error| format!("could not create {}: {error}", package.display()))?;
    let images = BTreeMap::from([("logo.png".to_string(), BUILTIN_LOGO_PNG.to_vec())]);
    write_skin_package(&package, BUILTIN_SKIN_TOML, &images)?;
    Ok(package)
}

#[cfg(test)]
mod tests;

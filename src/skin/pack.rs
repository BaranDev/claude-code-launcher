use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use super::active::load_skin_file;
use super::commands::is_valid_new_name;
use super::file::read_text_before_images;
use super::{
    Layer, Skin, SkinIssue, issue, load_skin_package, parse_skin, resolve_skin_path, try_load_skin,
    write_skin_package,
};
use crate::settings::Settings;
use crate::setup::apply_skin::apply_active_skin;

fn list_referenced_files(skin: &Skin) -> Vec<String> {
    let layer_files = skin.layers.iter().filter_map(|layer| match layer {
        Layer::Image(image) => Some(image.file.clone()),
        _ => None,
    });
    skin.logo
        .file
        .clone()
        .into_iter()
        .chain(skin.header.image.clone())
        .chain(skin.text.title_image.clone())
        .chain(skin.terminal.icon.clone())
        .chain(skin.terminal.background.clone())
        .chain(layer_files)
        .collect()
}

fn is_plain_file_name(name: &str) -> bool {
    !name.contains(['/', '\\', ':']) && !name.contains("..")
}

fn read_picture(folder: &Path, file: &str) -> Result<Vec<u8>, String> {
    if !is_plain_file_name(file) {
        return Err(format!(
            "`{file}` must be a plain file name to go in a skin file. Move it next to skin.toml."
        ));
    }
    let path = resolve_skin_path(folder, file)?;
    fs::read(&path).map_err(|error| format!("could not read `{file}`: {error}"))
}

fn has_explicit_logo(text: &str) -> bool {
    text.parse::<Table>()
        .ok()
        .and_then(|table| table.get("logo").and_then(Value::as_table).cloned())
        .is_some_and(|logo| logo.contains_key("file"))
}

fn list_required_files(skin: &Skin, text: &str) -> Vec<String> {
    let logo = skin.logo.file.clone().unwrap_or_default();
    let is_logo_required = has_explicit_logo(text);
    list_referenced_files(skin)
        .into_iter()
        .filter(|file| is_logo_required || *file != logo)
        .collect()
}

pub(crate) fn read_pictures(
    folder: &Path,
    skin: &Skin,
    text: &str,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut images = BTreeMap::new();
    for file in list_required_files(skin, text) {
        let bytes = read_picture(folder, &file)?;
        images.insert(file, bytes);
    }
    let logo = skin.logo.file.clone().unwrap_or_default();
    if folder.join(&logo).is_file() {
        images.insert(logo.clone(), read_picture(folder, &logo)?);
    }
    Ok(images)
}

fn explain_bad_name(name: &str) -> String {
    format!("`{name}` is not a valid skin name. Use 1 to 40 letters, digits, - or _.")
}

fn read_folder_name(folder: &Path) -> Result<String, String> {
    let resolved = folder
        .canonicalize()
        .map_err(|error| format!("could not read {}: {error}", folder.display()))?;
    let name = resolved
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string();
    match is_valid_new_name(&name) {
        true => Ok(name),
        false => Err(explain_bad_name(&name)),
    }
}

fn read_folder_skin(folder: &Path) -> Result<(String, Skin), String> {
    let file = resolve_skin_path(folder, "skin.toml")?;
    let text = fs::read_to_string(&file)
        .map_err(|error| format!("could not read {}: {error}", file.display()))?;
    let (skin, _) = parse_skin(&text, Some(folder.to_path_buf()));
    Ok((text, skin))
}

fn validate_package(staging: &Path) -> Result<(), String> {
    match load_skin_package(staging) {
        Ok(_) => Ok(()),
        Err(problem) => Err(problem.to_string()),
    }
}

fn move_into_place(staging: &Path, target: &Path) -> Result<(), String> {
    fs::rename(staging, target).map_err(|error| {
        let _ = fs::remove_file(staging);
        format!("could not write {}: {error}", target.display())
    })
}

fn write_staged_package(
    staging: &Path,
    text: &str,
    folder: &Path,
    skin: &Skin,
) -> Result<(), String> {
    let images = read_pictures(folder, skin, text)?;
    write_skin_package(staging, text, &images)?;
    let checked = validate_package(staging);
    if checked.is_err() {
        let _ = fs::remove_file(staging);
    }
    checked
}

pub fn pack_skin(
    folder: &Path,
    launcher_dir: &Path,
    should_overwrite: bool,
) -> Result<PathBuf, String> {
    let name = read_folder_name(folder)?;
    let skins_dir = launcher_dir.join("skins");
    let target = skins_dir.join(format!("{name}.cclskin"));
    if target.exists() && !should_overwrite {
        return Err(format!("{} already exists", target.display()));
    }
    let (text, skin) = read_folder_skin(folder)?;
    fs::create_dir_all(&skins_dir)
        .map_err(|error| format!("could not create {}: {error}", skins_dir.display()))?;
    let staging = skins_dir.join(format!("{name}.cclskin.packing"));
    write_staged_package(&staging, &text, folder, &skin)?;
    move_into_place(&staging, &target)?;
    Ok(target)
}

fn write_unpacked_files(temp: &Path, text: &str, skin: &Skin) -> io::Result<()> {
    fs::create_dir_all(temp)?;
    fs::write(temp.join("skin.toml"), text)?;
    skin.images
        .iter()
        .try_for_each(|(file, bytes)| fs::write(temp.join(file), bytes))
}

pub(super) fn replace_folder(temp: &Path, target: &Path) -> io::Result<()> {
    if !target.exists() {
        return fs::rename(temp, target);
    }
    let mut backup_name = target.as_os_str().to_os_string();
    backup_name.push(".backup");
    let backup = PathBuf::from(backup_name);
    let _ = fs::remove_dir_all(&backup);
    fs::rename(target, &backup)?;
    match fs::rename(temp, target) {
        Ok(()) => {
            let _ = fs::remove_dir_all(&backup);
            Ok(())
        }
        Err(error) => {
            let _ = fs::rename(&backup, target);
            Err(error)
        }
    }
}

fn build_folder(temp: &Path, target: &Path, text: &str, skin: &Skin) -> io::Result<()> {
    write_unpacked_files(temp, text, skin)?;
    replace_folder(temp, target)
}

pub fn unpack_skin(
    name: &str,
    launcher_dir: &Path,
    should_overwrite: bool,
) -> Result<PathBuf, String> {
    if !is_valid_new_name(name) {
        return Err(explain_bad_name(name));
    }
    let skins_dir = launcher_dir.join("skins");
    let target = skins_dir.join(name);
    if target.exists() && !should_overwrite {
        return Err(format!("{} already exists", target.display()));
    }
    let package = skins_dir.join(format!("{name}.cclskin"));
    if !package.is_file() {
        return Err(format!("no skin file named `{name}.cclskin` was found"));
    }
    let (skin, _) = load_skin_package(&package).map_err(|problem| problem.to_string())?;
    let text = read_text_before_images(&package).map_err(|problem| problem.to_string())?;
    let temp = skins_dir.join(format!("{name}.unpacking"));
    let _ = fs::remove_dir_all(&temp);
    let built = build_folder(&temp, &target, &text, &skin);
    if built.is_err() {
        let _ = fs::remove_dir_all(&temp);
    }
    built.map_err(|error| format!("could not write {}: {error}", target.display()))?;
    Ok(target)
}

fn save_active_skin(name: &str, launcher_dir: &Path, claude_dir: &Path) -> Result<(), String> {
    let mut settings = Settings::load(launcher_dir, claude_dir);
    settings.skin = name.to_string();
    settings
        .save(launcher_dir)
        .map_err(|error| format!("could not save the settings: {error}"))
}

pub fn use_skin(
    name: &str,
    launcher_dir: &Path,
    claude_dir: &Path,
) -> Result<Option<String>, String> {
    use_skin_with(name, launcher_dir, claude_dir, None)
}

pub fn use_skin_with(
    name: &str,
    launcher_dir: &Path,
    claude_dir: &Path,
    local_app_data: Option<&Path>,
) -> Result<Option<String>, String> {
    try_load_skin(name, launcher_dir).map_err(|problem| problem.message)?;
    save_active_skin(name, launcher_dir, claude_dir)?;
    apply_active_skin(launcher_dir, local_app_data)
        .map_err(|error| format!("the skin was saved, but applying it failed: {error}"))
}

pub fn find_name_clash(name: &str, launcher_dir: &Path) -> Option<SkinIssue> {
    let skins_dir = launcher_dir.join("skins");
    let has_file = skins_dir.join(format!("{name}.cclskin")).is_file();
    let has_folder = skins_dir.join(name).join("skin.toml").is_file();
    match has_file && has_folder {
        true => Some(issue(
            "skin",
            format!(
                "`{name}` exists as both a file and a folder, so the file is used and the folder is ignored"
            ),
        )),
        false => None,
    }
}

pub fn load_skin_target(
    target: &str,
    launcher_dir: &Path,
) -> Result<(Skin, Vec<SkinIssue>), SkinIssue> {
    let path = Path::new(target);
    let is_path = target.contains(['/', '\\']) || target.ends_with(".cclskin");
    let is_package =
        is_path && path.is_file() && path.extension().is_some_and(|ext| ext == "cclskin");
    match (is_package, is_path && path.is_dir()) {
        (true, _) => load_skin_package(path),
        (false, true) => load_skin_file(path),
        (false, false) => try_load_skin(target, launcher_dir),
    }
}

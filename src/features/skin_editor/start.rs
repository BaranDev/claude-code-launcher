use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use toml::{Table, Value};

use super::doc::EditorDoc;
use super::layers::write_default_layers;
use crate::skin::{
    BUILTIN_LOGO_PNG, BUILTIN_SKIN_TOML, Skin, check_new_skin_name, find_builtin_skin_bytes,
    load_skin_package_bytes, read_pictures, resolve_skin_path, try_load_skin,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartingPoint {
    CopyActive,
    Builtin(String),
    Blank,
}

type Source = (Table, BTreeMap<String, Vec<u8>>);

fn parse_table(text: &str) -> Result<Table, String> {
    let mut table = text
        .parse::<Table>()
        .map_err(|error| format!("The skin is not valid TOML: {}", error.message()))?;
    table.remove("images");
    Ok(table)
}

fn add_builtin_logo(skin: &Skin, images: &mut BTreeMap<String, Vec<u8>>) {
    let logo = skin.logo.file.as_deref().unwrap_or("logo.png");
    if logo != "logo.png" || images.contains_key("logo.png") {
        return;
    }
    images.insert("logo.png".to_string(), BUILTIN_LOGO_PNG.to_vec());
}

fn read_builtin_source(name: &str) -> Result<Source, String> {
    let bytes =
        find_builtin_skin_bytes(name).ok_or_else(|| format!("`{name}` is not a built-in skin."))?;
    let (skin, _) = load_skin_package_bytes(bytes).map_err(|problem| problem.message)?;
    let text = String::from_utf8_lossy(bytes);
    let mut images = skin.images.clone();
    add_builtin_logo(&skin, &mut images);
    Ok((parse_table(&text)?, images))
}

fn read_folder_source(folder: &Path, skin: &Skin) -> Result<Source, String> {
    let file = resolve_skin_path(folder, "skin.toml")?;
    let text = fs::read_to_string(&file)
        .map_err(|error| format!("Could not read {}: {error}", file.display()))?;
    let mut images = read_pictures(folder, skin, &text)?;
    add_builtin_logo(skin, &mut images);
    Ok((parse_table(&text)?, images))
}

fn read_package_source(path: &Path, skin: &Skin) -> Result<Source, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let mut images = skin.images.clone();
    add_builtin_logo(skin, &mut images);
    Ok((parse_table(&text)?, images))
}

fn read_active_source(active_skin: &str, launcher_dir: &Path) -> Result<Source, String> {
    let (skin, _) = try_load_skin(active_skin, launcher_dir).map_err(|problem| problem.message)?;
    if let Some(folder) = &skin.dir {
        return read_folder_source(folder, &skin);
    }
    let package = launcher_dir
        .join("skins")
        .join(format!("{active_skin}.cclskin"));
    match package.is_file() {
        true => read_package_source(&package, &skin),
        false => read_builtin_source(active_skin),
    }
}

fn is_sky_layer(layer: &Value) -> bool {
    layer.get("type").and_then(Value::as_str) == Some("sky")
}

fn read_blank_source() -> Result<Source, String> {
    let mut table = parse_table(BUILTIN_SKIN_TOML)?;
    let layers = table
        .get("layer")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let sky: Vec<Value> = layers.into_iter().filter(is_sky_layer).take(1).collect();
    table.insert("layer".to_string(), Value::Array(sky));
    let images = BTreeMap::from([("logo.png".to_string(), BUILTIN_LOGO_PNG.to_vec())]);
    Ok((table, images))
}

pub fn open_doc(
    start: StartingPoint,
    name: &str,
    launcher_dir: &Path,
    active_skin: &str,
) -> Result<EditorDoc, String> {
    check_new_skin_name(name, launcher_dir)?;
    let (mut table, images) = match start {
        StartingPoint::CopyActive => read_active_source(active_skin, launcher_dir)?,
        StartingPoint::Builtin(builtin) => read_builtin_source(&builtin)?,
        StartingPoint::Blank => read_blank_source()?,
    };
    table.insert("name".to_string(), Value::String(name.to_string()));
    write_default_layers(&mut table);
    Ok(EditorDoc {
        name: name.to_string(),
        table,
        images,
        is_dirty: false,
        has_saved: false,
    })
}

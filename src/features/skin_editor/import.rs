use std::collections::BTreeMap;
use std::path::Path;

use toml::Value;

use super::doc::EditorDoc;
use super::lookup::put_path;
use crate::skin::image::{load_sprite_bytes, read_png_bytes};

fn read_file_name(file: &Path) -> Result<String, String> {
    file.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| format!("{} is not a file", file.display()))
}

fn build_picture_name(name: &str) -> String {
    let plain = name.replace(['/', '\\', ':'], "-").replace("..", "-");
    match plain.to_ascii_lowercase().ends_with(".png") {
        true => plain,
        false => format!("{plain}.png"),
    }
}

fn build_numbered_name(name: &str, number: usize) -> String {
    match (number, name.rsplit_once('.')) {
        (1, _) => name.to_string(),
        (_, Some((stem, extension))) => format!("{stem}-{number}.{extension}"),
        (_, None) => format!("{name}-{number}"),
    }
}

fn pick_image_key(images: &BTreeMap<String, Vec<u8>>, name: &str, bytes: &[u8]) -> String {
    (1..)
        .map(|number| build_numbered_name(name, number))
        .find(|key| images.get(key).is_none_or(|stored| stored == bytes))
        .unwrap_or_else(|| name.to_string())
}

fn describe_frames(count: u32) -> String {
    match count {
        1 => "1 frame".to_string(),
        _ => format!("{count} frames"),
    }
}

pub fn import_picture(
    doc: &mut EditorDoc,
    field_path: &str,
    file: &Path,
    frames: u32,
) -> Result<String, String> {
    let name = read_file_name(file)?;
    let bytes = read_png_bytes(file)?;
    let sprite = load_sprite_bytes(&name, &bytes, frames)?;
    let key = pick_image_key(&doc.images, &build_picture_name(&name), &bytes);
    let mut table = doc.table.clone();
    put_path(&mut table, field_path, Value::String(key.clone()))?;
    doc.table = table;
    doc.images.insert(key.clone(), bytes);
    doc.is_dirty = true;
    Ok(format!(
        "{key}, {}x{}, {}",
        sprite.w,
        sprite.h,
        describe_frames(frames)
    ))
}

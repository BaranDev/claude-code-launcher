use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;

use toml::{Table, Value};

use super::base64::{decode_base64, encode_base64};
use super::{
    Layer, Skin, SkinIssue, issue, load_notification_picture, parse_skin, read_skin_table,
};

pub(super) fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.contains("..")
}

fn is_plain_png_name(name: &str) -> bool {
    is_plain_file_name(name) && name.to_ascii_lowercase().ends_with(".png")
}

fn decode_image(key: &str, value: &Value) -> Result<Vec<u8>, String> {
    if !is_plain_png_name(key) {
        return Err(
            "the name must be a plain file name ending in .png, so the picture is skipped"
                .to_string(),
        );
    }
    let Some(text) = value.as_str() else {
        return Err("expected the picture as base64 text in quotes".to_string());
    };
    decode_base64(text).map_err(|message| format!("{message}, so the picture is skipped"))
}

fn read_images(table: &Table, issues: &mut Vec<SkinIssue>) -> BTreeMap<String, Vec<u8>> {
    let mut images = BTreeMap::new();
    let Some(section) = table.get("images") else {
        return images;
    };
    let Some(section) = section.as_table() else {
        issues.push(issue("images", "expected an [images] section".to_string()));
        return images;
    };
    for (key, value) in section {
        match decode_image(key, value) {
            Ok(bytes) => {
                images.insert(key.clone(), bytes);
            }
            Err(message) => issues.push(issue(&format!("images.{key}"), message)),
        }
    }
    images
}

pub(crate) fn drop_layers_without_pictures(skin: &mut Skin, issues: &mut Vec<SkinIssue>) {
    let images = &skin.images;
    let mut index = 0;
    skin.layers.retain(|layer| {
        index += 1;
        let Layer::Image(image) = layer else {
            return true;
        };
        let has_picture = images.contains_key(&image.file);
        if !has_picture {
            issues.push(issue(
                &format!("layer[{}].file", index - 1),
                format!(
                    "`{}` is not in [images], so the layer is skipped",
                    image.file
                ),
            ));
        }
        has_picture
    });
}

pub fn find_size_warning(length: u64) -> Option<&'static str> {
    (length > 48 * 1024 * 1024)
        .then_some("This skin is over 48 MB and is getting big. It still works but loads slower.")
}

fn add_size_warning(path: &Path, issues: &mut Vec<SkinIssue>) {
    let length = fs::metadata(path).map_or(0, |meta| meta.len());
    if let Some(warning) = find_size_warning(length) {
        issues.push(issue("skin", warning.to_string()));
    }
}

fn explain_unreadable(error: std::io::Error) -> SkinIssue {
    issue("skin", format!("the skin file cannot be read: {error}"))
}

pub(super) fn read_text_before_images(path: &Path) -> Result<String, SkinIssue> {
    let reader = BufReader::new(File::open(path).map_err(explain_unreadable)?);
    let mut text = String::new();
    for line in reader.lines() {
        let line = line.map_err(explain_unreadable)?;
        if line.trim() == "[images]" {
            break;
        }
        text.push_str(&line);
        text.push('\n');
    }
    Ok(text)
}

pub fn read_skin_package_summary(path: &Path) -> Result<(Skin, Vec<SkinIssue>), SkinIssue> {
    let text = read_text_before_images(path)?;
    if let Err(error) = text.parse::<Table>() {
        let message = format!("the file is not valid TOML: {}", error.message());
        return Err(issue("skin", message));
    }
    let (skin, mut issues) = parse_skin(&text, None);
    add_size_warning(path, &mut issues);
    Ok((skin, issues))
}

pub fn load_skin_package(path: &Path) -> Result<(Skin, Vec<SkinIssue>), SkinIssue> {
    let bytes = fs::read(path).map_err(explain_unreadable)?;
    let (skin, mut issues) = load_skin_package_bytes(&bytes)?;
    add_size_warning(path, &mut issues);
    Ok((skin, issues))
}

pub fn load_skin_package_bytes(bytes: &[u8]) -> Result<(Skin, Vec<SkinIssue>), SkinIssue> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| issue("skin", "the skin file is not valid UTF-8 text".to_string()))?;
    let table = text.parse::<Table>().map_err(|error| {
        issue(
            "skin",
            format!("the file is not valid TOML: {}", error.message()),
        )
    })?;
    let (mut skin, mut issues) = read_skin_table(&table, None);
    skin.images = read_images(&table, &mut issues);
    drop_layers_without_pictures(&mut skin, &mut issues);
    load_notification_picture(&mut skin, &mut issues);
    Ok((skin, issues))
}

pub fn build_skin_package(
    toml_text: &str,
    images: &BTreeMap<String, Vec<u8>>,
) -> Result<String, String> {
    let table = toml_text
        .parse::<Table>()
        .map_err(|error| format!("the skin text is not valid TOML: {}", error.message()))?;
    if table.contains_key("images") {
        return Err("the skin text already has an [images] table".to_string());
    }
    let mut text = toml_text.trim_end().to_string();
    text.push('\n');
    if !images.is_empty() {
        text.push_str("\n[images]\n");
    }
    for (key, bytes) in images {
        let quoted_key = Value::String(key.clone());
        let quoted_value = Value::String(encode_base64(bytes));
        text.push_str(&format!("{quoted_key} = {quoted_value}\n"));
    }
    Ok(text)
}

pub fn write_package_text(path: &Path, text: &str) -> Result<(), String> {
    let mut temp_name = path.as_os_str().to_os_string();
    temp_name.push(".tmp");
    let temp = Path::new(&temp_name);
    let unwritable = |error: std::io::Error| format!("could not write {}: {error}", path.display());
    let written = fs::write(temp, text).and_then(|()| fs::rename(temp, path));
    written.map_err(|error| {
        let _ = fs::remove_file(temp);
        unwritable(error)
    })
}

pub fn write_skin_package(
    path: &Path,
    toml_text: &str,
    images: &BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    write_package_text(path, &build_skin_package(toml_text, images)?)
}

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use super::lookup::{find_default, find_path, put_path};
use super::parse::parse_input;
use crate::skin::{
    Field, FieldKind, MAX_PACKAGE_BYTES, Skin, SkinIssue, build_skin_package, builtin_skin,
    check_new_skin_name, drop_layers_without_pictures, explain_package_size, list_fields,
    list_layer_fields, parse_skin, write_package_text,
};

#[derive(Clone, Debug, PartialEq)]
pub struct EditorDoc {
    pub name: String,
    pub table: Table,
    pub images: BTreeMap<String, Vec<u8>>,
    pub is_dirty: bool,
    pub has_saved: bool,
}

pub fn read_value(doc: &EditorDoc, path: &str) -> Option<Value> {
    find_path(&doc.table, path)
        .cloned()
        .or_else(|| find_default(&doc.table, path))
}

pub fn set_value(doc: &mut EditorDoc, field: &Field, input: &str) -> Result<(), String> {
    let value = parse_input(&field.kind, input)?;
    let is_changed = read_value(doc, field.path).as_ref() != Some(&value);
    put_path(&mut doc.table, field.path, value)?;
    doc.is_dirty |= is_changed;
    Ok(())
}

fn write_table_text(table: &Table) -> Result<String, String> {
    toml::to_string(table).map_err(|error| format!("The skin cannot be written, {error}"))
}

pub fn preview_skin(doc: &EditorDoc) -> (Skin, Vec<SkinIssue>) {
    let text = match write_table_text(&doc.table) {
        Ok(text) => text,
        Err(message) => {
            let problem = SkinIssue {
                path: "skin".to_string(),
                message,
            };
            return (builtin_skin(), vec![problem]);
        }
    };
    let (mut skin, mut issues) = parse_skin(&text, None);
    skin.images = doc.images.clone();
    drop_layers_without_pictures(&mut skin, &mut issues);
    (skin, issues)
}

fn read_picture_name(doc: &EditorDoc, path: &str) -> Option<String> {
    match read_value(doc, path)? {
        Value::String(name) => Some(name),
        _ => None,
    }
}

fn list_referenced_pictures(doc: &EditorDoc) -> BTreeSet<String> {
    let from_schema = list_fields()
        .iter()
        .filter(|field| field.kind == FieldKind::Image)
        .filter_map(|field| read_picture_name(doc, field.path));
    let layer_count = doc
        .table
        .get("layer")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let from_layers = (0..layer_count).flat_map(|at| list_layer_pictures(doc, at));
    from_schema.chain(from_layers).collect()
}

fn list_layer_pictures(doc: &EditorDoc, at: usize) -> Vec<String> {
    let kind = find_path(&doc.table, &format!("layers.{at}.type")).and_then(Value::as_str);
    let Some(kind) = kind else {
        return Vec::new();
    };
    list_layer_fields(kind)
        .iter()
        .filter(|field| field.kind == FieldKind::Image)
        .filter_map(|field| read_picture_name(doc, &format!("layers.{at}.{}", field.path)))
        .collect()
}

pub fn save_doc(doc: &mut EditorDoc, launcher_dir: &Path) -> Result<PathBuf, String> {
    save_doc_within(doc, launcher_dir, MAX_PACKAGE_BYTES)
}

pub fn save_doc_within(
    doc: &mut EditorDoc,
    launcher_dir: &Path,
    limit: u64,
) -> Result<PathBuf, String> {
    if !doc.has_saved {
        check_new_skin_name(&doc.name, launcher_dir)?;
    }
    let text = write_table_text(&doc.table)?;
    let referenced = list_referenced_pictures(doc);
    let mut kept = doc.images.clone();
    kept.retain(|name, _| referenced.contains(name));
    let package = build_skin_package(&text, &kept)?;
    let length = package.len() as u64;
    if length > limit {
        return Err(format!(
            "The skin cannot be saved because {}",
            explain_package_size(length)
        ));
    }
    let skins_dir = launcher_dir.join("skins");
    fs::create_dir_all(&skins_dir)
        .map_err(|error| format!("Could not create {} because {error}", skins_dir.display()))?;
    let path = skins_dir.join(format!("{}.cclskin", doc.name));
    write_package_text(&path, &package)?;
    doc.images = kept;
    doc.is_dirty = false;
    doc.has_saved = true;
    Ok(path)
}

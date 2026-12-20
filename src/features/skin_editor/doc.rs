use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use super::lookup::{find_default, find_path, put_path};
use super::parse::parse_input;
use crate::skin::{
    Field, Skin, SkinIssue, builtin_skin, drop_layers_without_pictures, parse_skin,
    write_skin_package,
};

#[derive(Clone, Debug, PartialEq)]
pub struct EditorDoc {
    pub name: String,
    pub table: Table,
    pub images: BTreeMap<String, Vec<u8>>,
    pub is_dirty: bool,
}

pub fn read_value(doc: &EditorDoc, path: &str) -> Option<Value> {
    find_path(&doc.table, path)
        .cloned()
        .or_else(|| find_default(&doc.table, path))
}

pub fn set_value(doc: &mut EditorDoc, field: &Field, input: &str) -> Result<(), String> {
    let value = parse_input(&field.kind, input)?;
    put_path(&mut doc.table, field.path, value)?;
    doc.is_dirty = true;
    Ok(())
}

fn write_table_text(table: &Table) -> Result<String, String> {
    toml::to_string(table).map_err(|error| format!("The skin cannot be written: {error}"))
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

pub fn save_doc(doc: &mut EditorDoc, launcher_dir: &Path) -> Result<PathBuf, String> {
    let text = write_table_text(&doc.table)?;
    let skins_dir = launcher_dir.join("skins");
    fs::create_dir_all(&skins_dir)
        .map_err(|error| format!("Could not create {}: {error}", skins_dir.display()))?;
    let path = skins_dir.join(format!("{}.cclskin", doc.name));
    write_skin_package(&path, &text, &doc.images)?;
    doc.is_dirty = false;
    Ok(path)
}

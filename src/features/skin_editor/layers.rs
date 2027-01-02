use toml::{Table, Value};

use super::doc::{EditorDoc, read_value};
use super::lookup::put_path;
use super::parse::parse_input;
use crate::skin::{Field, LAYER_TYPE_NAMES, MAX_LAYERS, list_layer_fields};

pub fn describe_layer_cap() -> String {
    format!("A skin holds up to {MAX_LAYERS} layers")
}

pub fn list_layer_types() -> &'static [&'static str] {
    &LAYER_TYPE_NAMES
}

pub fn write_default_layers(table: &mut Table) {
    if table.contains_key("layer") {
        return;
    }
    let layers = [
        "sky",
        "stars",
        "meteors",
        "sun",
        "mountains",
        "horizon",
        "grid",
        "title",
    ]
    .map(|name| Table::from_iter([("type".to_string(), Value::from(name))]));
    table.insert("layer".to_string(), Value::from(layers.to_vec()));
}

fn read_layer_items(doc: &mut EditorDoc) -> Option<&mut Vec<Value>> {
    doc.table.get_mut("layer")?.as_array_mut()
}

fn count_layers(doc: &EditorDoc) -> usize {
    doc.table
        .get("layer")
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

fn insert_layer_item(doc: &mut EditorDoc, at: usize, layer: Value) {
    let items = doc
        .table
        .entry("layer")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(items) = items.as_array_mut() {
        items.insert(at, layer);
    }
}

pub fn add_layer(doc: &mut EditorDoc, layer_type: &str, at: usize) -> Result<(), String> {
    if !LAYER_TYPE_NAMES.contains(&layer_type) {
        return Err(format!("There is no layer type {layer_type}."));
    }
    let count = count_layers(doc);
    if count >= MAX_LAYERS {
        return Err(describe_layer_cap());
    }
    if at > count {
        return Err(format!("There is no place {at} in the layer list."));
    }
    let mut layer = Table::new();
    layer.insert("type".to_string(), Value::String(layer_type.to_string()));
    insert_layer_item(doc, at, Value::Table(layer));
    for field in list_layer_fields(layer_type) {
        fill_default(doc, at, field);
    }
    doc.is_dirty = true;
    Ok(())
}

fn fill_default(doc: &mut EditorDoc, at: usize, field: &Field) {
    if field.path == "type" {
        return;
    }
    let path = format!("layers.{at}.{}", field.path);
    let Some(value) = read_value(doc, &path) else {
        return;
    };
    let _ = put_path(&mut doc.table, &path, value);
}

pub fn remove_layer(doc: &mut EditorDoc, at: usize) -> bool {
    let Some(items) = read_layer_items(doc) else {
        return false;
    };
    if at >= items.len() {
        return false;
    }
    items.remove(at);
    doc.is_dirty = true;
    true
}

pub fn duplicate_layer(doc: &mut EditorDoc, at: usize) -> bool {
    if count_layers(doc) >= MAX_LAYERS {
        return false;
    }
    let Some(items) = read_layer_items(doc) else {
        return false;
    };
    let Some(copy) = items.get(at).cloned() else {
        return false;
    };
    items.insert(at + 1, copy);
    doc.is_dirty = true;
    true
}

pub fn move_layer(doc: &mut EditorDoc, at: usize, is_up: bool) -> bool {
    let Some(items) = read_layer_items(doc) else {
        return false;
    };
    let Some(target) = (match is_up {
        true => at.checked_sub(1),
        false => at.checked_add(1),
    }) else {
        return false;
    };
    if at >= items.len() || target >= items.len() {
        return false;
    }
    items.swap(at, target);
    doc.is_dirty = true;
    true
}

pub fn set_layer_value(
    doc: &mut EditorDoc,
    at: usize,
    field: &Field,
    input: &str,
) -> Result<(), String> {
    let value = parse_input(&field.kind, input)?;
    if at >= count_layers(doc) {
        return Err(format!("There is no layer {at}."));
    }
    let path = format!("layers.{at}.{}", field.path);
    let is_changed = read_value(doc, &path).as_ref() != Some(&value);
    put_path(&mut doc.table, &path, value)?;
    doc.is_dirty |= is_changed;
    Ok(())
}

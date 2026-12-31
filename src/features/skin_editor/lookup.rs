use std::sync::OnceLock;

use toml::{Table, Value};

use crate::skin::{BUILTIN_SKIN_TOML, fallback_default};

fn read_builtin_table() -> &'static Table {
    static BUILTIN: OnceLock<Table> = OnceLock::new();
    BUILTIN.get_or_init(|| BUILTIN_SKIN_TOML.parse::<Table>().unwrap_or_default())
}

fn split_path(path: &str) -> Vec<&str> {
    let segments: Vec<&str> = path.split('.').collect();
    match segments.as_slice() {
        ["layers", rest @ ..] => std::iter::once("layer")
            .chain(rest.iter().copied())
            .collect(),
        _ => segments,
    }
}

fn step_into<'a>(node: &'a Value, segment: &str) -> Option<&'a Value> {
    match node {
        Value::Table(table) => table.get(segment),
        Value::Array(items) => items.get(segment.parse::<usize>().ok()?),
        _ => None,
    }
}

fn step_into_mut<'a>(node: &'a mut Value, segment: &str) -> Result<&'a mut Value, String> {
    match node {
        Value::Table(table) => Ok(table
            .entry(segment)
            .or_insert_with(|| Value::Table(Table::new()))),
        Value::Array(items) => segment
            .parse::<usize>()
            .ok()
            .and_then(|index| items.get_mut(index))
            .ok_or_else(|| format!("There is no layer {segment}.")),
        _ => Err(format!("Cannot set {segment} here.")),
    }
}

fn find_in_table<'a>(table: &'a Table, segments: &[&str]) -> Option<&'a Value> {
    let (first, rest) = segments.split_first()?;
    let mut node = table.get(*first)?;
    for segment in rest {
        node = step_into(node, segment)?;
    }
    Some(node)
}

fn put_at(node: &mut Value, segments: &[&str], value: Value) -> Result<(), String> {
    let Some((head, rest)) = segments.split_first() else {
        *node = value;
        return Ok(());
    };
    let child = step_into_mut(node, head)?;
    put_at(child, rest, value)
}

pub fn find_path<'a>(table: &'a Table, path: &str) -> Option<&'a Value> {
    find_in_table(table, &split_path(path))
}

pub fn put_path(table: &mut Table, path: &str, value: Value) -> Result<(), String> {
    let mut root = Value::Table(std::mem::take(table));
    let outcome = put_at(&mut root, &split_path(path), value);
    if let Value::Table(restored) = root {
        *table = restored;
    }
    outcome
}

fn parse_fallback(text: &str) -> Option<Value> {
    if text.is_empty() {
        return None;
    }
    format!("value = {text}")
        .parse::<Table>()
        .ok()?
        .remove("value")
}

fn find_builtin_layer_value(layer_type: &str, key: &str) -> Option<Value> {
    let layers = read_builtin_table().get("layer")?.as_array()?;
    let layer = layers
        .iter()
        .find(|layer| layer.get("type").and_then(Value::as_str) == Some(layer_type))?;
    layer.get(key).cloned()
}

fn find_layer_default(table: &Table, path: &str) -> Option<Value> {
    let segments = split_path(path);
    let [_, index, key] = segments.as_slice() else {
        return None;
    };
    let layer = find_in_table(table, &["layer", index])?;
    let layer_type = layer.get("type")?.as_str()?;
    find_builtin_layer_value(layer_type, key)
        .or_else(|| fallback_default(&format!("layer.{layer_type}.{key}")).and_then(parse_fallback))
}

fn find_followed_color(path: &str) -> Option<&'static str> {
    match path.strip_prefix("notifications.")? {
        "background" => Some("colors.highlight_bg"),
        "text" => Some("colors.text"),
        "dim" => Some("colors.dim"),
        "done" => Some("colors.label"),
        "problem" => Some("colors.accent"),
        "attention" => Some("colors.neon"),
        _ => None,
    }
}

pub fn find_default(table: &Table, path: &str) -> Option<Value> {
    if let Some(color) = find_followed_color(path) {
        return find_path(table, color)
            .cloned()
            .or_else(|| find_default(table, color));
    }
    if path.starts_with("layers.") {
        return find_layer_default(table, path);
    }
    find_path(read_builtin_table(), path)
        .cloned()
        .or_else(|| fallback_default(path).and_then(parse_fallback))
}

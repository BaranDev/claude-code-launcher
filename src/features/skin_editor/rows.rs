use toml::Value;

use super::doc::EditorDoc;
use super::sections::{SAVE_SECTION, SCENE_SECTION, is_in_section};
use super::state::EditorState;
use crate::skin::{Field, FieldKind, list_fields, list_layer_fields};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    Field(&'static Field),
    Layer(usize, &'static str),
    LayerField(usize, &'static Field),
    Save,
}

impl Row {
    pub fn read_path(&self) -> String {
        match self {
            Row::Field(field) => field.path.to_string(),
            Row::LayerField(at, field) => format!("layers.{at}.{}", field.path),
            Row::Layer(..) | Row::Save => String::new(),
        }
    }

    pub fn find_field(&self) -> Option<&'static Field> {
        match self {
            Row::Field(field) | Row::LayerField(_, field) => Some(field),
            Row::Layer(..) | Row::Save => None,
        }
    }
}

fn list_layer_kinds(doc: &EditorDoc) -> Vec<&'static str> {
    let items = doc
        .table
        .get("layer")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    items
        .iter()
        .map(|item| {
            let name = item.get("type").and_then(Value::as_str).unwrap_or("");
            crate::skin::LAYER_TYPE_NAMES
                .iter()
                .find(|known| **known == name)
                .copied()
                .unwrap_or("unknown")
        })
        .collect()
}

pub fn count_layers(doc: &EditorDoc) -> usize {
    list_layer_kinds(doc).len()
}

fn list_open_layer_rows(doc: &EditorDoc, at: usize) -> Vec<Row> {
    let Some(kind) = list_layer_kinds(doc).get(at).copied() else {
        return Vec::new();
    };
    list_layer_fields(kind)
        .iter()
        .filter(|field| field.path != "type")
        .map(|field| Row::LayerField(at, field))
        .collect()
}

fn list_section_rows(doc: &EditorDoc, section: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    for field in list_fields()
        .iter()
        .filter(|field| is_in_section(section, field.path))
    {
        match field.kind {
            FieldKind::Layers => rows.extend(
                list_layer_kinds(doc)
                    .into_iter()
                    .enumerate()
                    .map(|(at, kind)| Row::Layer(at, kind)),
            ),
            _ => rows.push(Row::Field(field)),
        }
    }
    rows
}

pub fn list_rows(state: &EditorState, doc: &EditorDoc) -> Vec<Row> {
    if state.section == SAVE_SECTION {
        return vec![Row::Save];
    }
    match (state.section == SCENE_SECTION, state.open_layer) {
        (true, Some(at)) => list_open_layer_rows(doc, at),
        _ => list_section_rows(doc, state.section),
    }
}

pub fn find_selected_row(state: &EditorState, doc: &EditorDoc) -> Option<Row> {
    list_rows(state, doc).get(state.field).copied()
}

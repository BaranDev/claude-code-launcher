use super::doc::{EditorDoc, read_value};
use super::layers::{
    add_layer, duplicate_layer, list_layer_types, move_layer, remove_layer, set_layer_value,
    write_default_layers,
};
use super::start::{StartingPoint, open_doc};
use crate::skin::{LAYER_TYPE_NAMES, list_layer_fields, parse_skin};

fn open_blank() -> EditorDoc {
    let launcher = tempfile::tempdir().unwrap();
    open_doc(StartingPoint::Blank, "mine", launcher.path(), "synthwave").unwrap()
}

fn read_layer_types(doc: &EditorDoc) -> Vec<String> {
    doc.table["layer"]
        .as_array()
        .unwrap()
        .iter()
        .map(|layer| layer["type"].as_str().unwrap().to_string())
        .collect()
}

fn clear_dirty(doc: &mut EditorDoc) {
    doc.is_dirty = false;
}

#[test]
fn layer_types_come_from_the_shared_list() {
    assert_eq!(list_layer_types(), LAYER_TYPE_NAMES.as_slice());
}

#[test]
fn layer_ops_at_the_edges() {
    let mut doc = open_blank();
    let count = read_layer_types(&doc).len();
    for _ in 0..count {
        assert!(remove_layer(&mut doc, 0));
    }
    assert!(read_layer_types(&doc).is_empty());
    clear_dirty(&mut doc);
    assert!(!remove_layer(&mut doc, 0));
    assert!(!doc.is_dirty);
    add_layer(&mut doc, "sky", 0).unwrap();
    assert!(!move_layer(&mut doc, 0, true));
    assert!(!move_layer(&mut doc, 0, false));
    assert!(!move_layer(&mut doc, 5, true));
    assert!(!duplicate_layer(&mut doc, 5));
    assert!(add_layer(&mut doc, "sky", 9).is_err());
    assert!(add_layer(&mut doc, "nope", 0).is_err());
    assert_eq!(read_layer_types(&doc), vec!["sky"]);
    assert!(remove_layer(&mut doc, 0));
    assert!(read_layer_types(&doc).is_empty());
}

#[test]
fn move_swaps_neighbours_and_marks_dirty() {
    let mut doc = open_blank();
    add_layer(&mut doc, "sky", 0).unwrap();
    add_layer(&mut doc, "stars", 1).unwrap();
    let before = read_layer_types(&doc);
    clear_dirty(&mut doc);
    assert!(move_layer(&mut doc, 0, false));
    let after = read_layer_types(&doc);
    assert_eq!(after[0], before[1]);
    assert_eq!(after[1], before[0]);
    assert!(doc.is_dirty);
    assert!(move_layer(&mut doc, 1, true));
    assert_eq!(read_layer_types(&doc), before);
}

#[test]
fn add_respects_the_32_layer_cap() {
    let mut doc = open_blank();
    for at in read_layer_types(&doc).len()..32 {
        add_layer(&mut doc, "stars", at).unwrap();
    }
    clear_dirty(&mut doc);
    let error = add_layer(&mut doc, "stars", 0).unwrap_err();
    assert_eq!(error, "A skin holds up to 32 layers");
    assert_eq!(read_layer_types(&doc).len(), 32);
    assert!(!doc.is_dirty);
    assert!(!duplicate_layer(&mut doc, 0));
    assert_eq!(read_layer_types(&doc).len(), 32);
}

#[test]
fn add_fills_schema_defaults() {
    let mut doc = open_blank();
    add_layer(&mut doc, "stars", 0).unwrap();
    assert!(doc.is_dirty);
    assert_eq!(read_layer_types(&doc)[0], "stars");
    for field in list_layer_fields("stars") {
        let path = format!("layers.0.{}", field.path);
        assert!(read_value(&doc, &path).is_some(), "{path}");
    }
}

#[test]
fn duplicate_copies_fields() {
    let mut doc = open_blank();
    add_layer(&mut doc, "stars", 0).unwrap();
    let density = list_layer_fields("stars")
        .iter()
        .find(|field| field.path == "density")
        .unwrap();
    set_layer_value(&mut doc, 0, density, "0.7").unwrap();
    clear_dirty(&mut doc);
    assert!(duplicate_layer(&mut doc, 0));
    assert!(doc.is_dirty);
    let layers = doc.table["layer"].as_array().unwrap();
    assert_eq!(layers[0], layers[1]);
}

#[test]
fn layer_field_edit_validates_per_type() {
    let mut doc = open_blank();
    add_layer(&mut doc, "image", 0).unwrap();
    let frames = list_layer_fields("image")
        .iter()
        .find(|field| field.path == "frames")
        .unwrap();
    clear_dirty(&mut doc);
    let before = doc.table.clone();
    assert!(set_layer_value(&mut doc, 0, frames, "many").is_err());
    assert_eq!(doc.table, before);
    let anchor = list_layer_fields("image")
        .iter()
        .find(|field| field.path == "anchor")
        .unwrap();
    assert!(set_layer_value(&mut doc, 0, anchor, "nowhere").is_err());
    assert_eq!(doc.table, before);
    assert!(!doc.is_dirty);
    assert!(set_layer_value(&mut doc, 9, frames, "2").is_err());
    assert_eq!(doc.table, before);
    set_layer_value(&mut doc, 0, frames, "4").unwrap();
    assert!(doc.is_dirty);
    assert_eq!(
        read_value(&doc, "layers.0.frames").unwrap().as_integer(),
        Some(4)
    );
    set_layer_value(&mut doc, 0, frames, "0").unwrap();
    assert_eq!(
        read_value(&doc, "layers.0.frames").unwrap().as_integer(),
        Some(1)
    );
}

#[test]
fn a_skin_without_layers_opens_with_the_default_scene() {
    let mut table = toml::Table::new();
    write_default_layers(&mut table);
    let shown = parse_skin(&toml::to_string(&table).unwrap(), None);
    assert_eq!(shown, parse_skin("", None));
    table.insert("layer".to_string(), toml::Value::Array(Vec::new()));
    write_default_layers(&mut table);
    assert!(table["layer"].as_array().unwrap().is_empty());
}

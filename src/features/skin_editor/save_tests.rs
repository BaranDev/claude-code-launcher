use toml::{Table, Value};

use super::doc::{EditorDoc, save_doc, save_doc_within};
use super::start::{StartingPoint, open_doc};

fn open_blank(launcher: &std::path::Path) -> EditorDoc {
    open_doc(StartingPoint::Blank, "mine", launcher, "synthwave").unwrap()
}

fn add_image_layer(doc: &mut EditorDoc, file: &str) {
    let layer: Table = format!("type = \"image\"\nfile = \"{file}\"\n")
        .parse()
        .unwrap();
    let items = doc.table["layer"].as_array_mut().unwrap();
    items.push(Value::Table(layer));
}

#[test]
fn save_prunes_unreferenced_pictures() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    add_image_layer(&mut doc, "kept.png");
    for name in ["kept.png", "old.png"] {
        doc.images.insert(name.to_string(), vec![1, 2, 3]);
    }
    let path = save_doc(&mut doc, launcher.path()).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("\"kept.png\" ="), "{text}");
    assert!(text.contains("\"logo.png\" ="), "{text}");
    assert!(!text.contains("old.png"), "{text}");
    let names: Vec<&str> = doc.images.keys().map(String::as_str).collect();
    assert_eq!(names, ["kept.png", "logo.png"]);
}

#[test]
fn save_refuses_over_the_file_cap() {
    let launcher = tempfile::tempdir().unwrap();
    let mut doc = open_blank(launcher.path());
    doc.images.insert("old.png".to_string(), vec![9; 64]);
    doc.is_dirty = true;
    let error = save_doc_within(&mut doc, launcher.path(), 200).unwrap_err();
    assert!(error.contains("larger than the 48 MB limit"), "{error}");
    assert!(!launcher.path().join("skins").join("mine.cclskin").exists());
    assert!(doc.images.contains_key("old.png"));
    assert!(doc.is_dirty);
}
